use super::VERSION;

#[test]
fn version_is_non_empty() {
  assert!(!VERSION.is_empty());
}

#[cfg(all(feature = "std", feature = "transport", feature = "serde"))]
mod regressions;

#[cfg(all(feature = "std", feature = "transport", feature = "serde"))]
mod transport_tests {
  use core::{
    fmt,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
    time::Duration,
  };
  use std::{collections::VecDeque, sync::Mutex};

  use grvtcurl_proto::{
    DecodeError, EndpointOptions, Environment, HttpMethod, WsEvent,
    http::{market::GetCurrencies, trading::CancelOrder},
    network::{
      COOKIE_HEADER, RETRY_AFTER_HEADER, SET_COOKIE_HEADER, X_GRVT_ACCOUNT_ID_HEADER,
      X_RATELIMIT_REMAINING_HEADER, X_RATELIMIT_RESET_HEADER,
    },
  };
  use grvtcurl_types::{
    AccountId, ErrorCode, EvmAddress, HexBytes32, InstrumentName, Nonce, OrderId, SubAccountId,
    TimestampMs, TimestampNs,
    rest::{
      auth::{ApiKeyLoginRequest, SessionCredentials, WalletLoginRequest},
      trading::{CancelOrderRequest, Signature},
    },
    ws::{WsRateSelector, WsSelector, WsStream},
  };
  use tidecurl_transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsFrame,
    http_types::{HeaderMap, HeaderName, HeaderValue, StatusCode, Version},
  };

  use crate::{
    FailedResponse,
    http::{AsyncHttpClient, HttpClientError, SyncHttpClient, parse_rate_limit_headers},
    ws::{AsyncWsClient, SyncWsClient, WsClientOptions, WsEndpoint},
  };

  fn block_on<F: Future>(fut: F) -> F::Output {
    let mut cx = Context::from_waker(Waker::noop());
    let mut fut = Box::pin(fut);
    loop {
      match Pin::as_mut(&mut fut).poll(&mut cx) {
        Poll::Ready(out) => return out,
        Poll::Pending => std::thread::yield_now(),
      }
    }
  }

  #[derive(Debug, Clone, PartialEq, Eq)]
  struct MockErr(&'static str);

  impl fmt::Display for MockErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
      f.write_str(self.0)
    }
  }

  impl std::error::Error for MockErr {}

  struct MockHttp {
    requests: Mutex<Vec<RawHttpRequest>>,
    responses: Mutex<VecDeque<Result<RawHttpResponse, MockErr>>>,
  }

  impl MockHttp {
    fn new(responses: Vec<Result<RawHttpResponse, MockErr>>) -> Self {
      Self {
        requests: Mutex::new(Vec::new()),
        responses: Mutex::new(responses.into()),
      }
    }

    fn take_requests(&self) -> Vec<RawHttpRequest> {
      core::mem::take(&mut *self.requests.lock().unwrap())
    }
  }

  impl SyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send(&self, request: RawHttpRequest) -> Result<RawHttpResponse, Self::Error> {
      self.requests.lock().unwrap().push(request);
      self
        .responses
        .lock()
        .unwrap()
        .pop_front()
        .unwrap_or(Err(MockErr("no mock HTTP response queued")))
    }
  }

  impl AsyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send<'a>(
      &'a self,
      request: RawHttpRequest,
    ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
      let result = SyncHttpTransport::send(self, request);
      Box::pin(async move { result })
    }
  }

  fn raw_response(status: u16, body: &[u8]) -> RawHttpResponse {
    RawHttpResponse::new(
      StatusCode::from_u16(status).unwrap(),
      Version::HTTP_11,
      HeaderMap::new(),
      body.to_vec(),
    )
  }

  fn login_response(cookie: &str, account_id: &str) -> RawHttpResponse {
    let mut headers = HeaderMap::new();
    headers.append(
      HeaderName::from_static(SET_COOKIE_HEADER),
      HeaderValue::from_str(&format!("gravity={cookie}; Path=/; HttpOnly; Max-Age=3600")).unwrap(),
    );
    headers.insert(
      HeaderName::from_static(X_GRVT_ACCOUNT_ID_HEADER),
      HeaderValue::from_str(account_id).unwrap(),
    );
    RawHttpResponse::new(
      StatusCode::OK,
      Version::HTTP_11,
      headers,
      br#"{"location":""}"#.to_vec(),
    )
  }

  fn sample_sig(v: u8) -> Signature {
    let mut hex64 = String::from("0x");
    for _ in 0..64 {
      hex64.push('a');
    }
    Signature::new(
      EvmAddress::try_new("0x1111111111111111111111111111111111111111").unwrap(),
      HexBytes32::try_new(&hex64).unwrap(),
      HexBytes32::try_new(&hex64).unwrap(),
      v,
      TimestampNs::new(1_800_000_000_000_000_000),
      Nonce::new(1),
    )
  }

  #[test]
  fn sync_and_async_http_clients_login_route_hosts_and_redact_cookie() {
    let currencies_body = br#"{"result":[{"id":3,"symbol":"USDT","balance_decimals":6,"quantity_multiplier":"1000000"}]}"#;
    let ack_body = br#"{"result":{"ack":true}}"#;
    let mock = MockHttp::new(vec![
      Ok(raw_response(200, currencies_body)),
      Ok(login_response("secret-gravity-jwt", "acc_main_001")),
      Ok(raw_response(200, ack_body)),
      Ok(raw_response(200, currencies_body)),
      Err(MockErr("connection refused")),
    ]);
    let mut client = SyncHttpClient::official(Environment::Mainnet, mock);

    let currencies = client.execute(&GetCurrencies).unwrap().into_body();
    assert_eq!(currencies.len(), 1);
    assert_eq!(currencies[0].symbol().as_str(), "USDT");

    // Authenticated operation fails before any transport I/O when no session is present.
    let cancel_op = CancelOrder::new(
      CancelOrderRequest::new(SubAccountId::new(42)).with_order_id(OrderId::from("0x1")),
    );
    assert!(client.execute(&cancel_op).unwrap_err().is_missing_session());

    // Edge API key login stores session credentials and enables Trade Data requests.
    let creds = client
      .login_api_key(ApiKeyLoginRequest::new("grvt-api-secret"))
      .unwrap()
      .into_body();
    assert_eq!(creds.gravity_cookie(), "secret-gravity-jwt");
    assert_eq!(creds.account_id().as_str(), "acc_main_001");

    let ack = client.execute(&cancel_op).unwrap().into_body();
    assert!(ack.ack());

    // Public Market Data request after login still must NOT leak the gravity cookie.
    let _ = client.execute(&GetCurrencies).unwrap();

    // Transport error propagates cleanly.
    assert!(client.execute(&GetCurrencies).unwrap_err().is_transport());

    let reqs = client.transport().take_requests();
    assert_eq!(reqs.len(), 5);
    assert_eq!(reqs[0].method(), HttpMethod::Post);
    assert_eq!(
      reqs[0].url(),
      "https://market-data.grvt.io/full/v1/currency"
    );
    assert!(!reqs[0].headers().contains_key(COOKIE_HEADER));

    assert_eq!(reqs[1].url(), "https://edge.grvt.io/auth/api_key/login");
    assert!(!reqs[1].headers().contains_key(COOKIE_HEADER));

    assert_eq!(reqs[2].url(), "https://trades.grvt.io/full/v1/cancel_order");
    let cookie_hdr = reqs[2].headers().get(COOKIE_HEADER).unwrap();
    assert_eq!(cookie_hdr.to_str().unwrap(), "gravity=secret-gravity-jwt");
    assert!(cookie_hdr.is_sensitive());
    assert!(!format!("{:?}", reqs[2]).contains("secret-gravity-jwt"));
    assert_eq!(
      reqs[2]
        .headers()
        .get(X_GRVT_ACCOUNT_ID_HEADER)
        .unwrap()
        .to_str()
        .unwrap(),
      "acc_main_001"
    );

    assert!(!reqs[3].headers().contains_key(COOKIE_HEADER));

    // Async mirror: custom Edge + Trades URLs and wallet login.
    let custom_ep = EndpointOptions::official(Environment::Testnet)
      .with_edge_rest_url("https://edge.grvt.example")
      .with_trades_rest_url("https://trades.grvt.example");
    let mut async_client = AsyncHttpClient::from_endpoint_options(
      &custom_ep,
      MockHttp::new(vec![
        Ok(login_response("async-jwt-secret", "acc_async_02")),
        Ok(raw_response(200, ack_body)),
      ]),
    )
    .unwrap();
    assert!(
      block_on(async_client.execute(&cancel_op))
        .unwrap_err()
        .is_missing_session()
    );

    let wallet_req = WalletLoginRequest::new(
      EvmAddress::try_new("0x1111111111111111111111111111111111111111").unwrap(),
      sample_sig(27),
    );
    let async_creds = block_on(async_client.login_wallet(wallet_req))
      .unwrap()
      .into_body();
    assert_eq!(async_creds.account_id().as_str(), "acc_async_02");
    assert!(
      block_on(async_client.execute(&cancel_op))
        .unwrap()
        .into_body()
        .ack()
    );

    let async_reqs = async_client.transport().take_requests();
    assert_eq!(async_reqs.len(), 2);
    assert_eq!(
      async_reqs[0].url(),
      "https://edge.grvt.example/auth/wallet/login"
    );
    assert_eq!(
      async_reqs[1].url(),
      "https://trades.grvt.example/full/v1/cancel_order"
    );
    let async_cookie = async_reqs[1].headers().get(COOKIE_HEADER).unwrap();
    assert!(async_cookie.is_sensitive());
    assert!(!format!("{:?}", async_reqs[1]).contains("async-jwt-secret"));
  }

  fn raw_response_with_headers(
    status: StatusCode,
    headers: &[(&'static str, &str)],
    body: &[u8],
  ) -> RawHttpResponse {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
      map.append(
        HeaderName::from_static(name),
        HeaderValue::from_str(value).unwrap(),
      );
    }
    RawHttpResponse::new(status, Version::HTTP_11, map, body.to_vec())
  }

  fn unwrap_decode_failure<E: fmt::Debug>(err: HttpClientError<E>) -> FailedResponse<DecodeError> {
    match err {
      HttpClientError::Decode(failed) => failed,
      other => panic!("expected HttpClientError::Decode, got {other:?}"),
    }
  }

  fn sample_full_answer_responses() -> Vec<Result<RawHttpResponse, MockErr>> {
    let rate_limit_body = br#"{"code":1006,"message":"rate limit exceeded","status":429}"#;
    let challenge_html = b"<html><body>Challenge required</body></html>";
    let ok_html = b"<!doctype html><html><body>Access verification</body></html>";
    let forbidden_html = b"<html><title>403 Forbidden</title></html>";
    let currencies_body = br#"{"result":[{"id":3,"symbol":"USDT","balance_decimals":6,"quantity_multiplier":"1000000"}]}"#;

    vec![
      // 1. 429 with Retry-After + GRVT rate-limit headers + GRVT ApiError body.
      Ok(raw_response_with_headers(
        StatusCode::TOO_MANY_REQUESTS,
        &[
          (RETRY_AFTER_HEADER, "15"),
          (X_RATELIMIT_REMAINING_HEADER, "0"),
          (X_RATELIMIT_RESET_HEADER, "60"),
        ],
        rate_limit_body,
      )),
      // 2. 202 with HTML firewall challenge page.
      Ok(raw_response_with_headers(
        StatusCode::ACCEPTED,
        &[
          ("content-type", "text/html; charset=utf-8"),
          ("x-waf-action", "challenge"),
        ],
        challenge_html,
      )),
      // 3. 200 with HTML page.
      Ok(raw_response_with_headers(
        StatusCode::OK,
        &[("content-type", "text/html"), ("x-proxy-block", "yes")],
        ok_html,
      )),
      // 4. 403 with HTML page.
      Ok(raw_response_with_headers(
        StatusCode::FORBIDDEN,
        &[("content-type", "text/html"), ("x-waf-block", "forbidden")],
        forbidden_html,
      )),
      // 5. 200 success with GRVT rate-limit headers.
      Ok(raw_response_with_headers(
        StatusCode::OK,
        &[
          (X_RATELIMIT_REMAINING_HEADER, "1495"),
          (X_RATELIMIT_RESET_HEADER, "42"),
        ],
        currencies_body,
      )),
      // 6. 200 login success with Set-Cookie, X-Grvt-Account-Id, and GRVT rate-limit headers.
      Ok(raw_response_with_headers(
        StatusCode::OK,
        &[
          (
            SET_COOKIE_HEADER,
            "gravity=login-jwt-ok; Path=/; HttpOnly; Max-Age=3600",
          ),
          (X_GRVT_ACCOUNT_ID_HEADER, "acc_login_ok"),
          (X_RATELIMIT_REMAINING_HEADER, "99"),
          (X_RATELIMIT_RESET_HEADER, "30"),
        ],
        br#"{"location":""}"#,
      )),
      // 7. 200 login failure (Set-Cookie present, X-Grvt-Account-Id missing) — preserves full
      //    response while redacting set-cookie in Debug.
      Ok(raw_response_with_headers(
        StatusCode::OK,
        &[
          (
            SET_COOKIE_HEADER,
            "gravity=leaked-cookie-secret; Path=/; HttpOnly",
          ),
          ("x-edge-trace", "trace-missing-account"),
        ],
        br#"{"location":""}"#,
      )),
      // 8. 429 login failure with Retry-After + GRVT ApiError body.
      Ok(raw_response_with_headers(
        StatusCode::TOO_MANY_REQUESTS,
        &[
          (RETRY_AFTER_HEADER, "25"),
          (X_RATELIMIT_REMAINING_HEADER, "0"),
        ],
        rate_limit_body,
      )),
    ]
  }

  fn assert_rate_limited_failure(failed: FailedResponse<DecodeError>, expected_delay_secs: u64) {
    let _: &crate::http::FailedResponse<DecodeError> = &failed;
    let _: &crate::transport::FailedResponse<DecodeError> = &failed;

    assert_eq!(failed.response().status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
      failed.response().retry_after(),
      Some(Duration::from_secs(expected_delay_secs))
    );
    let rl = parse_rate_limit_headers(failed.response().headers());
    assert_eq!(
      rl.retry_after(),
      Some(Duration::from_secs(expected_delay_secs))
    );
    assert_eq!(rl.ratelimit_remaining(), Some(0));

    match failed.error() {
      DecodeError::Api(api) => {
        assert_eq!(api.code(), ErrorCode::RATE_LIMITED);
        assert!(api.is_rate_limit());
        assert_eq!(api.message(), "rate limit exceeded");
      }
      other => panic!("expected DecodeError::Api, got {other:?}"),
    }

    let (err, raw) = failed.into_parts();
    assert!(err.is_api());
    assert_eq!(raw.status(), StatusCode::TOO_MANY_REQUESTS);
  }

  #[test]
  fn sync_http_client_keeps_full_response_on_success_and_failure() {
    let mut client = SyncHttpClient::official(
      Environment::Mainnet,
      MockHttp::new(sample_full_answer_responses()),
    );

    // 1. 429 with Retry-After + GRVT ApiError body: status, delay, and error code from one value.
    let failed_429 = unwrap_decode_failure(client.execute(&GetCurrencies).unwrap_err());
    assert_eq!(
      parse_rate_limit_headers(failed_429.response().headers()).ratelimit_reset_secs(),
      Some(60)
    );
    assert_rate_limited_failure(failed_429, 15);

    // 2. 202 with HTML challenge page.
    let failed_202 = unwrap_decode_failure(client.execute(&GetCurrencies).unwrap_err());
    assert!(failed_202.error().is_json());
    assert_eq!(failed_202.response().status(), StatusCode::ACCEPTED);
    assert_eq!(
      failed_202.response().headers().get("x-waf-action").unwrap(),
      "challenge"
    );
    assert_eq!(
      failed_202.response().body(),
      b"<html><body>Challenge required</body></html>"
    );

    // 3. 200 with HTML page.
    let failed_200 = unwrap_decode_failure(client.execute(&GetCurrencies).unwrap_err());
    assert!(failed_200.error().is_json());
    assert_eq!(failed_200.response().status(), StatusCode::OK);
    assert_eq!(
      failed_200
        .response()
        .headers()
        .get("x-proxy-block")
        .unwrap(),
      "yes"
    );
    assert_eq!(
      failed_200.response().body(),
      b"<!doctype html><html><body>Access verification</body></html>"
    );

    // 4. 403 with HTML page.
    let failed_403 = unwrap_decode_failure(client.execute(&GetCurrencies).unwrap_err());
    assert!(failed_403.error().is_http_status());
    assert_eq!(failed_403.response().status(), StatusCode::FORBIDDEN);
    assert_eq!(
      failed_403.response().headers().get("x-waf-block").unwrap(),
      "forbidden"
    );
    assert_eq!(
      failed_403.response().body(),
      b"<html><title>403 Forbidden</title></html>"
    );

    // 5. Success with GRVT rate-limit headers: value and headers are both present.
    let ok_resp = client.execute(&GetCurrencies).unwrap();
    assert_eq!(ok_resp.status(), StatusCode::OK);
    assert_eq!(ok_resp.version(), Version::HTTP_11);
    let ok_rl = parse_rate_limit_headers(ok_resp.headers());
    assert_eq!(ok_rl.ratelimit_remaining(), Some(1495));
    assert_eq!(ok_rl.ratelimit_reset_secs(), Some(42));
    assert_eq!(ok_rl.retry_after(), None);
    let currencies = ok_resp.into_body();
    assert_eq!(currencies.len(), 1);
    assert_eq!(currencies[0].symbol().as_str(), "USDT");

    // 6. Login extracts session via decode_with and keeps status + response headers.
    let login_resp = client
      .login_api_key(ApiKeyLoginRequest::new("api-key-ok"))
      .unwrap();
    assert_eq!(login_resp.status(), StatusCode::OK);
    let login_rl = parse_rate_limit_headers(login_resp.headers());
    assert_eq!(login_rl.ratelimit_remaining(), Some(99));
    assert_eq!(login_rl.ratelimit_reset_secs(), Some(30));
    let creds = login_resp.into_body();
    assert_eq!(creds.gravity_cookie(), "login-jwt-ok");
    assert_eq!(creds.account_id().as_str(), "acc_login_ok");
    assert_eq!(client.session().credentials(), Some(&creds));

    // 7. Failed login preserves full response while redacting set-cookie in Debug.
    let failed_login = unwrap_decode_failure(
      client
        .login_api_key(ApiKeyLoginRequest::new("api-key-missing-acct"))
        .unwrap_err(),
    );
    assert!(failed_login.error().is_missing_session_header());
    assert_eq!(failed_login.response().status(), StatusCode::OK);
    assert_eq!(
      failed_login
        .response()
        .headers()
        .get("x-edge-trace")
        .unwrap(),
      "trace-missing-account"
    );
    assert!(!format!("{failed_login:?}").contains("leaked-cookie-secret"));

    // 8. 429 login failure preserves Retry-After + GRVT error code without clobbering session.
    let failed_login_429 = unwrap_decode_failure(
      client
        .login_api_key(ApiKeyLoginRequest::new("api-key-rate-limited"))
        .unwrap_err(),
    );
    assert_rate_limited_failure(failed_login_429, 25);
    assert_eq!(client.session().credentials(), Some(&creds));
  }

  #[test]
  fn async_http_client_keeps_full_response_on_success_and_failure() {
    let mut client = AsyncHttpClient::official(
      Environment::Mainnet,
      MockHttp::new(sample_full_answer_responses()),
    );

    // 1. 429 with Retry-After + GRVT ApiError body.
    let failed_429 = unwrap_decode_failure(block_on(client.execute(&GetCurrencies)).unwrap_err());
    assert_eq!(
      parse_rate_limit_headers(failed_429.response().headers()).ratelimit_reset_secs(),
      Some(60)
    );
    assert_rate_limited_failure(failed_429, 15);

    // 2. 202 with HTML challenge page.
    let failed_202 = unwrap_decode_failure(block_on(client.execute(&GetCurrencies)).unwrap_err());
    assert!(failed_202.error().is_json());
    assert_eq!(failed_202.response().status(), StatusCode::ACCEPTED);
    assert_eq!(
      failed_202.response().headers().get("x-waf-action").unwrap(),
      "challenge"
    );
    assert_eq!(
      failed_202.response().body(),
      b"<html><body>Challenge required</body></html>"
    );

    // 3. 200 with HTML page.
    let failed_200 = unwrap_decode_failure(block_on(client.execute(&GetCurrencies)).unwrap_err());
    assert!(failed_200.error().is_json());
    assert_eq!(failed_200.response().status(), StatusCode::OK);
    assert_eq!(
      failed_200
        .response()
        .headers()
        .get("x-proxy-block")
        .unwrap(),
      "yes"
    );
    assert_eq!(
      failed_200.response().body(),
      b"<!doctype html><html><body>Access verification</body></html>"
    );

    // 4. 403 with HTML page.
    let failed_403 = unwrap_decode_failure(block_on(client.execute(&GetCurrencies)).unwrap_err());
    assert!(failed_403.error().is_http_status());
    assert_eq!(failed_403.response().status(), StatusCode::FORBIDDEN);
    assert_eq!(
      failed_403.response().headers().get("x-waf-block").unwrap(),
      "forbidden"
    );
    assert_eq!(
      failed_403.response().body(),
      b"<html><title>403 Forbidden</title></html>"
    );

    // 5. Success with GRVT rate-limit headers.
    let ok_resp = block_on(client.execute(&GetCurrencies)).unwrap();
    assert_eq!(ok_resp.status(), StatusCode::OK);
    assert_eq!(ok_resp.version(), Version::HTTP_11);
    let ok_rl = parse_rate_limit_headers(ok_resp.headers());
    assert_eq!(ok_rl.ratelimit_remaining(), Some(1495));
    assert_eq!(ok_rl.ratelimit_reset_secs(), Some(42));
    assert_eq!(ok_rl.retry_after(), None);
    let currencies = ok_resp.into_body();
    assert_eq!(currencies.len(), 1);
    assert_eq!(currencies[0].symbol().as_str(), "USDT");

    // 6. Async login extracts session via decode_with and keeps status + response headers.
    let login_resp = block_on(client.login_api_key(ApiKeyLoginRequest::new("api-key-ok"))).unwrap();
    assert_eq!(login_resp.status(), StatusCode::OK);
    let login_rl = parse_rate_limit_headers(login_resp.headers());
    assert_eq!(login_rl.ratelimit_remaining(), Some(99));
    assert_eq!(login_rl.ratelimit_reset_secs(), Some(30));
    let creds = login_resp.into_body();
    assert_eq!(creds.gravity_cookie(), "login-jwt-ok");
    assert_eq!(creds.account_id().as_str(), "acc_login_ok");
    assert_eq!(client.session().credentials(), Some(&creds));

    // 7. Failed async login preserves full response while redacting set-cookie in Debug.
    let failed_login = unwrap_decode_failure(
      block_on(client.login_api_key(ApiKeyLoginRequest::new("api-key-missing-acct"))).unwrap_err(),
    );
    assert!(failed_login.error().is_missing_session_header());
    assert_eq!(failed_login.response().status(), StatusCode::OK);
    assert_eq!(
      failed_login
        .response()
        .headers()
        .get("x-edge-trace")
        .unwrap(),
      "trace-missing-account"
    );
    assert!(!format!("{failed_login:?}").contains("leaked-cookie-secret"));

    // 8. 429 async login failure preserves Retry-After + GRVT error code without clobbering session.
    let failed_login_429 = unwrap_decode_failure(
      block_on(client.login_api_key(ApiKeyLoginRequest::new("api-key-rate-limited"))).unwrap_err(),
    );
    assert_rate_limited_failure(failed_login_429, 25);
    assert_eq!(client.session().credentials(), Some(&creds));
  }

  #[derive(Debug)]
  struct MockWs {
    sent: Vec<WsFrame>,
    inbound: VecDeque<Option<WsFrame>>,
    closed: bool,
  }

  impl MockWs {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        sent: Vec::new(),
        inbound: inbound.into(),
        closed: false,
      }
    }
  }

  impl SyncWsTransport for MockWs {
    type Error = MockErr;

    fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
      self.sent.push(frame);
      Ok(())
    }

    fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
      Ok(self.inbound.pop_front().unwrap_or(Some(WsFrame::Close)))
    }

    fn close(&mut self) -> Result<(), Self::Error> {
      self.closed = true;
      Ok(())
    }
  }

  impl AsyncWsTransport for MockWs {
    type Error = MockErr;

    fn send_frame(&mut self, frame: WsFrame) -> BoxWsFuture<'_, Result<(), Self::Error>> {
      let res = SyncWsTransport::send_frame(self, frame);
      Box::pin(async move { res })
    }

    fn read_frame(&mut self) -> BoxWsFuture<'_, Result<Option<WsFrame>, Self::Error>> {
      let frame = self.inbound.pop_front().flatten();
      Box::pin(async move { Ok(frame) })
    }

    fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
      let res = SyncWsTransport::close(self);
      Box::pin(async move { res })
    }
  }

  struct MockWsConnector {
    seen_url: Mutex<Option<String>>,
    seen_headers: Mutex<Option<HeaderMap>>,
    inbound: Mutex<Vec<Option<WsFrame>>>,
  }

  impl MockWsConnector {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        seen_url: Mutex::new(None),
        seen_headers: Mutex::new(None),
        inbound: Mutex::new(inbound),
      }
    }
  }

  impl SyncWsConnector for MockWsConnector {
    type Transport = MockWs;

    fn connect(
      &self,
      options: &ResolvedWsConnectOptions,
    ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
      *self.seen_url.lock().unwrap() = Some(options.ws_url().to_owned());
      *self.seen_headers.lock().unwrap() = Some(options.default_headers().clone());
      let frames = core::mem::take(&mut *self.inbound.lock().unwrap());
      Ok(MockWs::new(frames))
    }
  }

  impl AsyncWsConnector for MockWsConnector {
    type Transport = MockWs;

    fn connect<'a>(
      &'a self,
      options: &'a ResolvedWsConnectOptions,
    ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>>
    {
      let res = SyncWsConnector::connect(self, options);
      Box::pin(async move { res })
    }
  }

  #[test]
  fn sync_and_async_ws_clients_connect_subscribe_rpc_and_redact_session() {
    let options = WsClientOptions::mainnet();
    let connector = MockWsConnector::new(vec![
      Some(WsFrame::Ping(vec![9, 8])),
      Some(WsFrame::Text(
        r#"{"jsonrpc":"2.0","id":1,"method":"subscribe","result":{"stream":"v1.book.d","subs":["BTC_USDT_Perp@500"],"unsubs":[],"num_snapshots":[1],"first_sequence_number":["101"],"latest_sequence_number":["100"]}}"#
          .to_owned(),
      )),
      Some(WsFrame::Text(
        r#"{"stream":"v1.book.d","selector":"BTC_USDT_Perp@500","sequence_number":"101","prev_sequence_number":"100","feed":{"event_time":"1","instrument":"BTC_USDT_Perp","bids":[],"asks":[]}}"#
          .to_owned(),
      )),
      Some(WsFrame::Close),
    ]);

    let mut client = SyncWsClient::connect(&connector, &options).unwrap();
    assert_eq!(
      connector.seen_url.lock().unwrap().as_deref(),
      Some("wss://market-data.grvt.io/ws/full")
    );
    assert!(
      !connector
        .seen_headers
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .contains_key(COOKIE_HEADER)
    );
    assert_eq!(client.endpoint(), WsEndpoint::MarketDataFull);

    let sel = WsSelector::Rate(WsRateSelector::new(
      InstrumentName::from("BTC_USDT_Perp"),
      500,
    ));
    let sub_id = client.subscribe(WsStream::BookDelta, [sel]).unwrap();
    assert_eq!(sub_id.map(|id| id.get()), Some(1));

    assert_eq!(
      client.next_event(Some(Duration::from_millis(50))).unwrap(),
      Some(WsEvent::Connected)
    );
    let ev1 = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert!(ev1.is_subscribe_ack());
    assert!(client.transport().sent.contains(&WsFrame::Pong(vec![9, 8])));

    let ev2 = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert!(ev2.is_push());

    assert!(client.next_event(None).unwrap_err().is_closed());
    client.close().unwrap();
    assert!(client.transport().closed);

    // Async Trade WS mirror with session credentials and Trade RPC cancel.
    let creds = SessionCredentials::new(
      "ws-secret-cookie",
      AccountId::from("acc_ws_1"),
      TimestampMs::new(i64::MAX),
    );
    let trade_opts = WsClientOptions::trades(Environment::Testnet, creds);
    assert!(!format!("{trade_opts:?}").contains("ws-secret-cookie"));

    let async_conn = MockWsConnector::new(vec![
      Some(WsFrame::Text(
        r#"{"jsonrpc":"2.0","id":1,"result":{"ack":true}}"#.to_owned(),
      )),
      Some(WsFrame::Close),
    ]);
    let mut async_client = block_on(AsyncWsClient::connect(&async_conn, &trade_opts)).unwrap();
    assert_eq!(
      async_conn.seen_url.lock().unwrap().as_deref(),
      Some("wss://trades.testnet.grvt.io/ws/full")
    );
    let seen = async_conn.seen_headers.lock().unwrap();
    let headers = seen.as_ref().unwrap();
    let ck = headers.get(COOKIE_HEADER).unwrap();
    assert_eq!(ck.to_str().unwrap(), "gravity=ws-secret-cookie");
    assert!(ck.is_sensitive());
    assert_eq!(
      headers
        .get(X_GRVT_ACCOUNT_ID_HEADER)
        .unwrap()
        .to_str()
        .unwrap(),
      "acc_ws_1"
    );

    let cancel_id = block_on(async_client.send_cancel_order(
      CancelOrderRequest::new(SubAccountId::new(1)).with_order_id(OrderId::from("0xabc")),
    ))
    .unwrap();
    assert_eq!(cancel_id.get(), 1);
    assert_eq!(
      block_on(async_client.next_event()).unwrap(),
      WsEvent::Connected
    );
    assert!(
      block_on(async_client.next_event())
        .unwrap()
        .is_rpc_ack_response()
    );
    assert!(block_on(async_client.next_event()).unwrap_err().is_closed());
    block_on(async_client.close()).unwrap();
    assert!(async_client.transport().closed);
  }

  #[cfg(feature = "ureq")]
  #[test]
  fn ureq_http_client_constructs_from_options() {
    let client = crate::UreqHttpClient::mainnet();
    assert_eq!(client.endpoints().environment(), Environment::Mainnet);
    let custom = crate::UreqHttpClient::from_options(
      &EndpointOptions::official(Environment::Testnet),
      &tidecurl_transport::HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().environment(), Environment::Testnet);
  }

  #[cfg(feature = "reqwest")]
  #[test]
  fn reqwest_http_client_constructs_from_options() {
    let client = crate::ReqwestHttpClient::testnet();
    assert_eq!(client.endpoints().environment(), Environment::Testnet);
    let custom = crate::ReqwestHttpClient::from_options(
      &EndpointOptions::official(Environment::Mainnet),
      &tidecurl_transport::HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().environment(), Environment::Mainnet);
  }

  #[cfg(feature = "tungstenite")]
  #[test]
  fn tungstenite_ws_client_validates_options() {
    let bad = WsClientOptions::mainnet().with_endpoints(
      EndpointOptions::official(Environment::Mainnet).with_market_data_ws_url("https://bad"),
    );
    assert!(
      crate::TungsteniteWsClient::connect_default(&bad)
        .unwrap_err()
        .is_endpoint_config()
    );
  }

  #[cfg(feature = "tokio-tungstenite")]
  #[test]
  fn tokio_tungstenite_ws_client_validates_options() {
    let bad = WsClientOptions::mainnet().with_endpoints(
      EndpointOptions::official(Environment::Mainnet).with_market_data_ws_url("https://bad"),
    );
    assert!(
      block_on(crate::TokioTungsteniteWsClient::connect_default(&bad))
        .unwrap_err()
        .is_endpoint_config()
    );
  }
}
