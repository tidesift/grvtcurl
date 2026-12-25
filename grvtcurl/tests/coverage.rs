#![cfg(all(feature = "std", feature = "transport", feature = "serde"))]

use core::{
  fmt,
  future::Future,
  pin::Pin,
  str::FromStr,
  task::{Context, Poll, Waker},
  time::Duration,
};
use std::{collections::VecDeque, sync::Mutex, thread};

#[cfg(any(feature = "ureq", feature = "reqwest"))]
use grvtcurl::transport::HttpClientOptions;
use grvtcurl::{
  http::{
    AsyncHttpClient, HttpClientError, SyncHttpClient, build_raw_request, parse_rate_limit_headers,
    parse_session_response,
  },
  proto::{
    AuthRequirement, CookieSessionTracker, DefaultJsonCodec, EncodedBody, EncodedRequest,
    EndpointHost, EndpointOptions, Endpoints, Environment, HttpMethod, JsonCodec,
    SessionAuthHeaders, WsEvent, WsSessionConfig,
    http::{
      account::GetFundingAccountSummary,
      market::GetCurrencies,
      trading::{CancelOrder, CreateOrder},
    },
    network::{COOKIE_HEADER, SET_COOKIE_HEADER, X_GRVT_ACCOUNT_ID_HEADER},
    ws::HeartbeatConfig,
  },
  transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsConnectOptions, WsFrame,
    http_types::{HeaderMap, HeaderName, HeaderValue, StatusCode, Version, header::CONTENT_TYPE},
  },
  types::{
    AccountId, ClientOrderId, Decimal, ErrorCode, EvmAddress, HexBytes32, InstrumentName, Nonce,
    OrderId, SubAccountId, ThinVec, TimeInForce, TimestampMs, TimestampNs, Utf8Bytes,
    rest::{
      auth::{ApiKeyLoginRequest, SessionCredentials, WalletLoginRequest},
      trading::{
        CancelAllOrdersRequest, CancelOnDisconnectRequest, CancelOrderRequest, CreateOrderRequest,
        Order, OrderLeg, OrderMetadata, Signature,
      },
    },
    ws::{WsRateSelector, WsSelector, WsStream},
  },
  ws::{AsyncWsClient, SyncWsClient, WsClientOptions, WsEndpoint, build_connect_options},
};

fn block_on<F: Future>(fut: F) -> F::Output {
  let mut cx = Context::from_waker(Waker::noop());
  let mut fut = Box::pin(fut);
  loop {
    match Pin::as_mut(&mut fut).poll(&mut cx) {
      Poll::Ready(out) => return out,
      Poll::Pending => thread::yield_now(),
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

#[derive(Debug)]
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
      .unwrap_or(Err(MockErr("no mock response")))
  }
}

impl AsyncHttpTransport for MockHttp {
  type Error = MockErr;

  fn send<'a>(
    &'a self,
    request: RawHttpRequest,
  ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
    let res = SyncHttpTransport::send(self, request);
    Box::pin(async move { res })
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
    HeaderValue::from_str(&format!("gravity={cookie}; Path=/; Max-Age=3600")).unwrap(),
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

fn valid_session(cookie: &str, account: &str) -> SessionCredentials {
  SessionCredentials::new(
    Utf8Bytes::copy_from_str(cookie),
    AccountId::from(account),
    TimestampMs::new(i64::MAX),
  )
}

fn expired_session() -> SessionCredentials {
  SessionCredentials::new(
    "expired-tok",
    AccountId::from("acc_old"),
    TimestampMs::new(1),
  )
}

fn sample_sig(v: u8) -> Signature {
  let mut hex64 = String::from("0x");
  for _ in 0..64 {
    hex64.push('b');
  }
  Signature::new(
    EvmAddress::try_new("0x1111111111111111111111111111111111111111").unwrap(),
    HexBytes32::try_new(&hex64).unwrap(),
    HexBytes32::try_new(&hex64).unwrap(),
    v,
    TimestampNs::new(1_800_000_000_000_000_000),
    Nonce::new(7),
  )
}

fn sample_order(v: u8) -> Order {
  let leg = OrderLeg::new(
    InstrumentName::from("BTC_USDT_Perp"),
    Decimal::from_str("0.25").unwrap(),
    Decimal::from_str("95000.5").unwrap(),
    true,
  );
  Order::new(
    SubAccountId::new(12345),
    TimeInForce::GoodTillTime,
    ThinVec::from(vec![leg]),
    sample_sig(v),
    OrderMetadata::new(ClientOrderId::from("cli-1")),
  )
}

#[derive(Debug)]
struct MockWs {
  sent: Vec<WsFrame>,
  inbound: VecDeque<Result<Option<WsFrame>, MockErr>>,
  fail_send: bool,
  fail_close: bool,
  closed: bool,
}

impl MockWs {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      sent: Vec::new(),
      inbound: inbound.into(),
      fail_send: false,
      fail_close: false,
      closed: false,
    }
  }
}

impl SyncWsTransport for MockWs {
  type Error = MockErr;

  fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
    if self.fail_send {
      return Err(MockErr("send failed"));
    }
    self.sent.push(frame);
    Ok(())
  }

  fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
    self.inbound.pop_front().unwrap_or(Ok(Some(WsFrame::Close)))
  }

  fn close(&mut self) -> Result<(), Self::Error> {
    if self.fail_close {
      return Err(MockErr("close failed"));
    }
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
    let res = self.inbound.pop_front().unwrap_or(Ok(None));
    Box::pin(async move { res })
  }

  fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let res = SyncWsTransport::close(self);
    Box::pin(async move { res })
  }
}

#[derive(Debug)]
struct MockWsConnector {
  fail_connect: bool,
  seen_url: Mutex<Option<String>>,
  seen_cookie: Mutex<Option<String>>,
  inbound: Mutex<Vec<Result<Option<WsFrame>, MockErr>>>,
}

impl MockWsConnector {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      fail_connect: false,
      seen_url: Mutex::new(None),
      seen_cookie: Mutex::new(None),
      inbound: Mutex::new(inbound),
    }
  }

  fn failing() -> Self {
    Self {
      fail_connect: true,
      seen_url: Mutex::new(None),
      seen_cookie: Mutex::new(None),
      inbound: Mutex::new(Vec::new()),
    }
  }
}

impl SyncWsConnector for MockWsConnector {
  type Transport = MockWs;

  fn connect(
    &self,
    options: &ResolvedWsConnectOptions,
  ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
    if self.fail_connect {
      return Err(MockErr("connect failed"));
    }
    *self.seen_url.lock().unwrap() = Some(options.ws_url().to_owned());
    *self.seen_cookie.lock().unwrap() = options
      .default_headers()
      .get(COOKIE_HEADER)
      .and_then(|v| v.to_str().ok())
      .map(str::to_owned);
    let frames = core::mem::take(&mut *self.inbound.lock().unwrap());
    Ok(MockWs::new(frames))
  }
}

impl AsyncWsConnector for MockWsConnector {
  type Transport = MockWs;

  fn connect<'a>(
    &'a self,
    options: &'a ResolvedWsConnectOptions,
  ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>> {
    let res = SyncWsConnector::connect(self, options);
    Box::pin(async move { res })
  }
}

#[test]
fn http_helpers_rate_limit_session_parsing_and_raw_request_builder() {
  let ep = Endpoints::mainnet();
  let creds = valid_session("tok-secret", "acc_1");
  let auth = SessionAuthHeaders::from_credentials(&creds);

  // Public request with Empty body gets no Content-Type and no Cookie even when auth is passed.
  let pub_empty = EncodedRequest::new(
    EndpointHost::MarketDataRest,
    HttpMethod::Get,
    Utf8Bytes::from_static("/full/v1/currency"),
    EncodedBody::Empty,
    AuthRequirement::Public,
    1,
    true,
  );
  let raw_pub = build_raw_request(&ep, &pub_empty, Some(&auth)).unwrap();
  assert_eq!(
    raw_pub.url(),
    "https://market-data.grvt.io/full/v1/currency"
  );
  assert!(!raw_pub.headers().contains_key(CONTENT_TYPE));
  assert!(!raw_pub.headers().contains_key(COOKIE_HEADER));

  // Authenticated request with JSON body attaches Content-Type, sensitive Cookie, and account ID.
  let auth_req = EncodedRequest::new(
    EndpointHost::TradesRest,
    HttpMethod::Post,
    Utf8Bytes::from_static("/full/v1/funding_account_summary"),
    EncodedBody::Json(b"{}".to_vec()),
    AuthRequirement::CookieSession,
    1,
    true,
  );
  let raw_auth = build_raw_request(&ep, &auth_req, Some(&auth)).unwrap();
  assert_eq!(
    raw_auth.headers().get(CONTENT_TYPE).unwrap(),
    "application/json"
  );
  let ck = raw_auth.headers().get(COOKIE_HEADER).unwrap();
  assert!(ck.is_sensitive());
  assert_eq!(ck.to_str().unwrap(), "gravity=tok-secret");
  assert_eq!(
    raw_auth.headers().get(X_GRVT_ACCOUNT_ID_HEADER).unwrap(),
    "acc_1"
  );

  // Authenticated request with session=None builds cleanly without cookie headers.
  let raw_no_sess = build_raw_request(&ep, &auth_req, None).unwrap();
  assert!(!raw_no_sess.headers().contains_key(COOKIE_HEADER));

  // Invalid header characters in cookie yield HttpOptionsError.
  let bad_auth = SessionAuthHeaders::from_credentials(&valid_session("bad\r\nval", "acc_1"));
  assert!(build_raw_request(&ep, &auth_req, Some(&bad_auth)).is_err());

  // parse_session_response success and missing-header error paths.
  let ok_login = login_response("jwt_abc", "acc_99");
  let parsed = parse_session_response(ok_login.headers(), TimestampMs::new(1_000_000)).unwrap();
  assert_eq!(parsed.gravity_cookie(), "jwt_abc");
  assert_eq!(parsed.account_id().as_str(), "acc_99");
  assert_eq!(parsed.expires_at(), TimestampMs::new(1_000_000 + 3_600_000));
  assert!(
    parse_session_response(raw_response(200, b"{}").headers(), TimestampMs::new(1_000)).is_err()
  );

  // parse_rate_limit_headers extracts Retry-After and X-RateLimit-*.
  let mut rl_headers = HeaderMap::new();
  rl_headers.insert(
    HeaderName::from_static("retry-after"),
    HeaderValue::from_static("12"),
  );
  rl_headers.insert(
    HeaderName::from_static("x-ratelimit-remaining"),
    HeaderValue::from_static("450"),
  );
  rl_headers.insert(
    HeaderName::from_static("x-ratelimit-reset"),
    HeaderValue::from_static("60"),
  );
  let rl_resp = RawHttpResponse::new(
    StatusCode::TOO_MANY_REQUESTS,
    Version::HTTP_11,
    rl_headers,
    b"{}".to_vec(),
  );
  let rl = parse_rate_limit_headers(rl_resp.headers());
  assert_eq!(rl.retry_after(), Some(Duration::from_secs(12)));
  assert_eq!(rl.ratelimit_remaining(), Some(450));
  assert_eq!(rl.ratelimit_reset_secs(), Some(60));
}

#[test]
fn http_clients_sync_async_accessors_sessions_codecs_and_errors() {
  let currencies_json = br#"{"result":[{"id":3,"symbol":"USDT","balance_decimals":6,"quantity_multiplier":"1000000"}]}"#;
  let ack_json = br#"{"result":{"ack":true}}"#;
  let api_err_json = br#"{"code":1000,"message":"unauthenticated","status":401}"#;

  let bad_ep = EndpointOptions::official(Environment::Mainnet).with_edge_rest_url("ftp://bad");
  assert!(SyncHttpClient::from_endpoint_options(&bad_ep, MockHttp::new(vec![])).is_err());
  assert!(AsyncHttpClient::from_endpoint_options(&bad_ep, MockHttp::new(vec![])).is_err());

  // SyncHttpClient full surface.
  let creds = valid_session("sync-cookie", "acc_sync");
  let tracker = CookieSessionTracker::new().with_refresh_lead_ms(10_000);
  let mut sync_client = SyncHttpClient::from_endpoint_options(
    &EndpointOptions::official(Environment::Testnet),
    MockHttp::new(vec![
      Ok(raw_response(200, currencies_json)),
      Ok(raw_response(401, api_err_json)),
      Ok(raw_response(200, ack_json)),
      Ok(login_response("new-sync-tok", "acc_new")),
      Ok(raw_response(401, api_err_json)),
      Ok(raw_response(200, b"{}")),
      Ok(login_response("wallet-sync-tok", "acc_wal")),
      Err(MockErr("sync timeout")),
    ]),
  )
  .unwrap()
  .with_session_tracker(tracker)
  .with_session(creds.clone())
  .with_opt_session(None)
  .with_opt_session(Some(creds.clone()));

  assert_eq!(sync_client.endpoints().environment(), Environment::Testnet);
  assert_eq!(sync_client.session().refresh_lead_ms(), 10_000);
  assert!(sync_client.session_headers().is_some());
  let _ = sync_client.session_mut();
  let _ = sync_client.transport_mut();

  // Expired session rejected as MissingSession before hitting transport.
  sync_client.set_session(expired_session());
  assert!(sync_client.session_headers().is_none());
  assert!(
    sync_client
      .execute(&GetFundingAccountSummary)
      .unwrap_err()
      .is_missing_session()
  );

  // Clear session -> still MissingSession.
  sync_client.clear_session();
  assert!(sync_client.session().credentials().is_none());
  assert!(
    sync_client
      .execute(&GetFundingAccountSummary)
      .unwrap_err()
      .is_missing_session()
  );

  // Restore valid session and run execute_with_codec, API decode error, and CancelOrder.
  sync_client.set_session(creds.clone());
  let currencies = sync_client
    .execute_with_codec(&GetCurrencies, &DefaultJsonCodec::default())
    .unwrap()
    .into_body();
  assert_eq!(currencies.len(), 1);

  let dec_err = sync_client.execute(&GetCurrencies).unwrap_err();
  assert!(dec_err.is_decode());
  assert!(!dec_err.to_string().is_empty());
  match dec_err {
    HttpClientError::Decode(failed) => {
      assert_eq!(failed.response().status(), StatusCode::UNAUTHORIZED);
      match failed.error() {
        grvtcurl::proto::DecodeError::Api(api) => {
          assert_eq!(api.code(), ErrorCode::UNAUTHENTICATED);
        }
        other => panic!("expected DecodeError::Api, got {other:?}"),
      }
    }
    other => panic!("expected Decode(FailedResponse), got {other:?}"),
  }

  let cancel_op = CancelOrder::new(
    CancelOrderRequest::new(SubAccountId::new(1)).with_order_id(OrderId::from("0x1")),
  );
  assert!(sync_client.execute(&cancel_op).unwrap().into_body().ack());

  // Encode error (empty api_key / bad cancel op).
  assert!(
    sync_client
      .login_api_key(ApiKeyLoginRequest::new("   "))
      .unwrap_err()
      .is_encode()
  );
  assert!(
    sync_client
      .execute(&CreateOrder::new(CreateOrderRequest::new(sample_order(26))))
      .unwrap_err()
      .is_encode()
  );

  // login_api_key ok, HTTP 401 API error, missing header error, login_wallet ok & encode error.
  let logged = sync_client
    .login_api_key(ApiKeyLoginRequest::new("my-key"))
    .unwrap()
    .into_body();
  assert_eq!(logged.gravity_cookie(), "new-sync-tok");
  assert!(
    sync_client
      .login_api_key(ApiKeyLoginRequest::new("my-key"))
      .unwrap_err()
      .is_decode()
  );
  assert!(
    sync_client
      .login_api_key(ApiKeyLoginRequest::new("my-key"))
      .unwrap_err()
      .is_decode()
  );
  let bad_wallet = WalletLoginRequest::new(
    EvmAddress::try_new("0x1111111111111111111111111111111111111111").unwrap(),
    sample_sig(26),
  );
  assert!(
    sync_client
      .login_wallet(bad_wallet)
      .unwrap_err()
      .is_encode()
  );
  let ok_wallet = WalletLoginRequest::new(
    EvmAddress::try_new("0x1111111111111111111111111111111111111111").unwrap(),
    sample_sig(28),
  );
  let wcreds = sync_client
    .login_wallet(ok_wallet.clone())
    .unwrap()
    .into_body();
  assert_eq!(wcreds.gravity_cookie(), "wallet-sync-tok");

  // Transport error + Options error via invalid cookie header in send_encoded.
  assert!(
    sync_client
      .execute(&GetCurrencies)
      .unwrap_err()
      .is_transport()
  );
  sync_client.set_session(valid_session("bad\r\ncookie", "acc_1"));
  assert!(sync_client.execute(&cancel_op).unwrap_err().is_options());
  let inner_sync = sync_client.into_transport();
  assert_eq!(inner_sync.requests.lock().unwrap().len(), 8);

  // AsyncHttpClient full surface.
  let mut async_client = AsyncHttpClient::new(
    Endpoints::mainnet(),
    MockHttp::new(vec![
      Ok(raw_response(200, currencies_json)),
      Err(MockErr("async down")),
      Ok(raw_response(500, b"boom")),
      Ok(login_response("async-api-tok", "acc_a1")),
      Ok(login_response("async-wal-tok", "acc_a2")),
    ]),
  )
  .with_session_tracker(CookieSessionTracker::new().with_refresh_lead_ms(5_000))
  .with_session(creds.clone())
  .with_opt_session(None)
  .with_opt_session(Some(creds.clone()));
  assert_eq!(async_client.endpoints().environment(), Environment::Mainnet);
  assert_eq!(async_client.session().refresh_lead_ms(), 5_000);
  assert!(async_client.session_headers().is_some());
  let _ = async_client.session_mut();
  let _ = async_client.transport_mut();

  async_client.clear_session();
  assert!(
    block_on(async_client.execute(&cancel_op))
      .unwrap_err()
      .is_missing_session()
  );
  async_client.set_session(creds);
  let c2 = block_on(async_client.execute_with_codec(&GetCurrencies, &DefaultJsonCodec::default()))
    .unwrap()
    .into_body();
  assert_eq!(c2.len(), 1);
  assert!(
    block_on(async_client.execute(&GetCurrencies))
      .unwrap_err()
      .is_transport()
  );
  assert!(
    block_on(async_client.execute(&GetCurrencies))
      .unwrap_err()
      .is_decode()
  );
  let a1 = block_on(async_client.login_api_key(ApiKeyLoginRequest::new("async-key")))
    .unwrap()
    .into_body();
  assert_eq!(a1.gravity_cookie(), "async-api-tok");
  let a2 = block_on(async_client.login_wallet(ok_wallet))
    .unwrap()
    .into_body();
  assert_eq!(a2.gravity_cookie(), "async-wal-tok");
  let inner_async = async_client.into_transport();
  assert_eq!(inner_async.requests.lock().unwrap().len(), 5);

  #[cfg(feature = "ureq")]
  {
    let u = grvtcurl::UreqHttpClient::testnet();
    assert_eq!(u.endpoints().environment(), Environment::Testnet);
    let staging = grvtcurl::UreqHttpClient::for_environment(Environment::Staging);
    assert_eq!(staging.endpoints().environment(), Environment::Staging);
    let ep_err =
      grvtcurl::UreqHttpClient::from_options(&bad_ep, &HttpClientOptions::new()).unwrap_err();
    assert!(ep_err.is_endpoint_config());
    let opt_err = grvtcurl::UreqHttpClient::from_options(
      &EndpointOptions::official(Environment::Mainnet),
      &HttpClientOptions::new().with_timeout(Duration::ZERO),
    )
    .unwrap_err();
    assert!(opt_err.is_options());
  }
  #[cfg(feature = "reqwest")]
  {
    let r = grvtcurl::ReqwestHttpClient::mainnet();
    assert_eq!(r.endpoints().environment(), Environment::Mainnet);
    let dev = grvtcurl::ReqwestHttpClient::for_environment(Environment::Dev);
    assert_eq!(dev.endpoints().environment(), Environment::Dev);
    let ep_err =
      grvtcurl::ReqwestHttpClient::from_options(&bad_ep, &HttpClientOptions::new()).unwrap_err();
    assert!(ep_err.is_endpoint_config());
    let opt_err = grvtcurl::ReqwestHttpClient::from_options(
      &EndpointOptions::official(Environment::Mainnet),
      &HttpClientOptions::new().with_timeout(Duration::ZERO),
    )
    .unwrap_err();
    assert!(opt_err.is_options());
  }
}

#[test]
fn ws_endpoint_options_and_connect_validation() {
  assert_eq!(WsEndpoint::default(), WsEndpoint::MarketDataFull);
  let cases = [
    (
      WsEndpoint::MarketDataFull,
      EndpointHost::MarketDataWs,
      "market-data-ws",
      false,
    ),
    (
      WsEndpoint::TradesFull,
      EndpointHost::TradesWs,
      "trades-ws",
      true,
    ),
    (
      WsEndpoint::MarketDataLite,
      EndpointHost::MarketDataLiteWs,
      "market-data-lite-ws",
      false,
    ),
    (
      WsEndpoint::TradesLite,
      EndpointHost::TradesLiteWs,
      "trades-lite-ws",
      true,
    ),
  ];
  for (ep, host, label, requires_session) in cases {
    assert_eq!(ep.host(), host);
    assert_eq!(ep.as_str(), label);
    assert_eq!(ep.to_string(), label);
    assert_eq!(ep.requires_session(), requires_session);
  }
  assert!(WsEndpoint::MarketDataFull.is_market_data_full());
  assert!(WsEndpoint::TradesFull.is_trades_full());
  assert!(WsEndpoint::MarketDataLite.is_market_data_lite());
  assert!(WsEndpoint::TradesLite.is_trades_lite());

  let creds = valid_session("ws-opt-secret", "acc_ws");
  let cfg = WsSessionConfig::new().with_use_global_sequence_number(true);
  let opts = WsClientOptions::default()
    .with_endpoints(EndpointOptions::official(Environment::Testnet))
    .with_endpoint(WsEndpoint::TradesLite)
    .with_connect_options(WsConnectOptions::new(
      "wss://trades.testnet.grvt.io/ws/lite",
    ))
    .with_session_config(cfg)
    .with_session(creds.clone())
    .with_opt_session(None)
    .with_opt_session(Some(creds.clone()));
  assert_eq!(opts.endpoints().environment(), Environment::Testnet);
  assert_eq!(opts.endpoint(), WsEndpoint::TradesLite);
  assert_eq!(opts.session_config(), cfg);
  assert_eq!(opts.session(), Some(&creds));
  assert_eq!(
    opts.connect_options().url(),
    "wss://trades.testnet.grvt.io/ws/lite"
  );
  assert_eq!(
    WsClientOptions::testnet().endpoints().environment(),
    Environment::Testnet
  );
  assert!(!format!("{opts:?}").contains("ws-opt-secret"));

  let (endpoints, resolved, resolved_cfg) = opts.resolve().unwrap();
  assert_eq!(endpoints.environment(), Environment::Testnet);
  assert_eq!(resolved.ws_url(), "wss://trades.testnet.grvt.io/ws/lite");
  assert_eq!(resolved_cfg, cfg);
  assert!(resolved.default_headers().contains_key(COOKIE_HEADER));

  // Public MarketDataLite never attaches cookies even if session is set.
  let pub_lite = WsClientOptions::mainnet()
    .with_endpoint(WsEndpoint::MarketDataLite)
    .with_session(creds.clone());
  let (_, pub_resolved, _) = pub_lite.resolve().unwrap();
  assert_eq!(pub_resolved.ws_url(), "wss://market-data.grvt.io/ws/lite");
  assert!(!pub_resolved.default_headers().contains_key(COOKIE_HEADER));

  // build_connect_options directly: public ignores session, bad header errors.
  let auth = SessionAuthHeaders::from_credentials(&creds);
  let direct_pub = build_connect_options(
    &endpoints,
    WsEndpoint::MarketDataFull,
    opts.connect_options(),
    Some(&auth),
  )
  .unwrap();
  assert!(!direct_pub.default_headers().contains_key(COOKIE_HEADER));
  let bad_auth = SessionAuthHeaders::from_credentials(&valid_session("bad\r\ncookie", "acc"));
  assert!(
    build_connect_options(
      &endpoints,
      WsEndpoint::TradesFull,
      opts.connect_options(),
      Some(&bad_auth),
    )
    .is_err()
  );

  // Validation errors: EndpointConfig, Options (zero connect timeout), MissingSession (absent + expired).
  let bad_ep_opts = WsClientOptions::mainnet().with_endpoints(
    EndpointOptions::official(Environment::Mainnet).with_market_data_ws_url("http://not-ws"),
  );
  assert!(bad_ep_opts.resolve().unwrap_err().is_endpoint_config());

  let bad_conn_opts = WsClientOptions::mainnet().with_connect_options(
    WsConnectOptions::new("wss://market-data.grvt.io/ws/full").with_connect_timeout(Duration::ZERO),
  );
  assert!(bad_conn_opts.resolve().unwrap_err().is_options());

  let missing_sess = WsClientOptions::mainnet().with_endpoint(WsEndpoint::TradesFull);
  assert!(missing_sess.resolve().unwrap_err().is_missing_session());

  let expired_sess = WsClientOptions::trades(Environment::Mainnet, expired_session());
  assert!(expired_sess.resolve().unwrap_err().is_missing_session());

  #[cfg(feature = "tungstenite")]
  {
    assert!(
      grvtcurl::TungsteniteWsClient::connect_default(&missing_sess)
        .unwrap_err()
        .is_missing_session()
    );
  }
  #[cfg(feature = "tokio-tungstenite")]
  {
    assert!(
      block_on(grvtcurl::TokioTungsteniteWsClient::connect_default(
        &missing_sess
      ))
      .unwrap_err()
      .is_missing_session()
    );
  }
}

#[test]
fn ws_clients_sync_and_async_complete_frame_rpc_and_heartbeat_coverage() {
  let codec = DefaultJsonCodec::default();
  let order = sample_order(28);
  let order_json = String::from_utf8(codec.encode_vec(&order).unwrap()).unwrap();
  let order_rpc_resp = format!(r#"{{"jsonrpc":"2.0","id":3,"result":{order_json}}}"#);

  let push1 = r#"{"stream":"v1.book.d","selector":"BTC_USDT_Perp@500","sequence_number":"101","prev_sequence_number":"100","feed":{"event_time":"1","instrument":"BTC_USDT_Perp","bids":[],"asks":[]}}"#;
  let push_gap = r#"{"stream":"v1.book.d","selector":"BTC_USDT_Perp@500","sequence_number":"105","prev_sequence_number":"104","feed":{"event_time":"2","instrument":"BTC_USDT_Perp","bids":[],"asks":[]}}"#;
  let ack_resp = r#"{"jsonrpc":"2.0","id":4,"result":{"ack":true}}"#;
  let err_resp =
    r#"{"jsonrpc":"2.0","id":5,"error":{"code":1000,"message":"denied","status":401}}"#;

  // Connect transport failures.
  assert!(
    SyncWsClient::connect(&MockWsConnector::failing(), &WsClientOptions::mainnet())
      .unwrap_err()
      .is_transport()
  );
  assert!(
    block_on(AsyncWsClient::connect(
      &MockWsConnector::failing(),
      &WsClientOptions::mainnet(),
    ))
    .unwrap_err()
    .is_transport()
  );

  // Zero-ping SyncWsClient: all RPCs, Binary valid/invalid, Ping, Pong, whitespace, SequenceGap+Push,
  // RpcOrderResponse, RpcAckResponse, RpcError, None timeout, Transport err, Close.
  let no_ping_cfg =
    WsSessionConfig::new().with_heartbeat(HeartbeatConfig::new().with_ping_interval_ms(0));
  let sync_opts = WsClientOptions::trades(
    Environment::Testnet,
    valid_session("sync-ws-tok", "acc_sync_ws"),
  )
  .with_session_config(no_ping_cfg);

  let sync_conn = MockWsConnector::new(vec![
    Ok(None),                                  // timeout with (Some, None) -> Ok(None)
    Ok(Some(WsFrame::Pong(vec![1]))),          // Pong -> ignored, loops
    Ok(Some(WsFrame::Ping(vec![2, 3]))),       // Ping -> Pong queued & sent, loops
    Ok(Some(WsFrame::Text("   ".to_owned()))), // Whitespace -> ignored, loops
    Ok(Some(WsFrame::Binary(push1.as_bytes().to_vec()))), // Binary valid UTF-8 -> Push
    Ok(Some(WsFrame::Text(push_gap.to_owned()))), // SequenceGap + Push queued
    Ok(Some(WsFrame::Text(order_rpc_resp.clone()))), // RpcOrderResponse
    Ok(Some(WsFrame::Text(ack_resp.to_owned()))), // RpcAckResponse
    Ok(Some(WsFrame::Text(err_resp.to_owned()))), // RpcError
    Ok(Some(WsFrame::Binary(vec![0xff, 0xfe]))), // Invalid UTF-8 -> Protocol(Decode)
    Ok(Some(WsFrame::Text("not-json".to_owned()))), // Invalid JSON -> Protocol(Decode)
    Err(MockErr("sync read boom")),            // Transport error
    Ok(Some(WsFrame::Close)),                  // Close -> Closed
  ]);

  let mut sync_ws = SyncWsClient::connect(&sync_conn, &sync_opts).unwrap();
  assert_eq!(sync_ws.endpoints().environment(), Environment::Testnet);
  assert_eq!(sync_ws.endpoint(), WsEndpoint::TradesFull);
  assert_eq!(sync_ws.next_timeout_delay(), None);
  assert!(sync_ws.session().is_connected());
  let _ = sync_ws.session_mut();
  assert_eq!(
    sync_conn.seen_cookie.lock().unwrap().as_deref(),
    Some("gravity=sync-ws-tok")
  );

  let sel = WsSelector::Rate(WsRateSelector::new(
    InstrumentName::from("BTC_USDT_Perp"),
    500,
  ));
  assert!(
    sync_ws
      .subscribe(WsStream::BookDelta, [sel.clone()])
      .unwrap()
      .is_some()
  );
  assert!(
    sync_ws
      .unsubscribe(WsStream::BookDelta, [sel])
      .unwrap()
      .is_some()
  );
  assert!(
    sync_ws
      .send_create_order(CreateOrderRequest::new(sample_order(26)))
      .unwrap_err()
      .is_protocol()
  );
  assert_eq!(
    sync_ws
      .send_create_order(CreateOrderRequest::new(order.clone()))
      .unwrap()
      .get(),
    3
  );
  assert_eq!(
    sync_ws
      .send_cancel_order(
        CancelOrderRequest::new(SubAccountId::new(1)).with_order_id(OrderId::from("0x1")),
      )
      .unwrap()
      .get(),
    4
  );
  assert_eq!(
    sync_ws
      .send_cancel_all_orders(CancelAllOrdersRequest::new(SubAccountId::new(1)))
      .unwrap()
      .get(),
    5
  );
  assert_eq!(
    sync_ws
      .send_cancel_on_disconnect(CancelOnDisconnectRequest::new(SubAccountId::new(1)))
      .unwrap()
      .get(),
    6
  );

  assert_eq!(
    sync_ws.next_event(Some(Duration::from_millis(5))).unwrap(),
    Some(WsEvent::Connected)
  );
  assert!(
    sync_ws
      .next_event(Some(Duration::from_millis(5)))
      .unwrap()
      .is_none()
  );
  assert!(sync_ws.next_event(None).unwrap().unwrap().is_push());
  assert!(
    sync_ws
      .transport()
      .sent
      .contains(&WsFrame::Pong(vec![2, 3]))
  );
  assert!(sync_ws.next_event(None).unwrap().unwrap().is_sequence_gap());
  assert!(sync_ws.next_event(None).unwrap().unwrap().is_push());
  assert!(
    sync_ws
      .next_event(None)
      .unwrap()
      .unwrap()
      .is_rpc_order_response()
  );
  assert!(
    sync_ws
      .next_event(None)
      .unwrap()
      .unwrap()
      .is_rpc_ack_response()
  );
  assert!(sync_ws.next_event(None).unwrap().unwrap().is_rpc_error());
  let utf8_err = sync_ws.next_event(None).unwrap_err();
  assert!(utf8_err.is_protocol());
  assert!(!utf8_err.to_string().is_empty());
  assert!(sync_ws.next_event(None).unwrap_err().is_protocol());
  assert!(sync_ws.next_event(None).unwrap_err().is_transport());
  assert!(sync_ws.next_event(None).unwrap_err().is_closed());
  assert_eq!(sync_ws.next_timeout_delay(), None);

  // Timed SyncWsClient: (Some, Some) and (None, Some) effective_timeout arms with default 20s heartbeat.
  let default_timed_conn = MockWsConnector::new(vec![Ok(None), Ok(None)]);
  let mut default_timed_ws =
    SyncWsClient::connect(&default_timed_conn, &WsClientOptions::mainnet()).unwrap();
  assert_eq!(
    default_timed_ws
      .next_event(Some(Duration::from_secs(60)))
      .unwrap(),
    Some(WsEvent::Connected)
  );
  assert!(default_timed_ws.next_timeout_delay().is_some());
  assert!(
    default_timed_ws
      .next_event(Some(Duration::from_secs(60)))
      .unwrap()
      .is_none()
  );
  assert!(default_timed_ws.next_event(None).unwrap().is_none());

  // Heartbeat Ping -> HeartbeatTimeout on SyncWsClient with generous margins against CI jitter.
  let fast_hb = WsSessionConfig::new().with_heartbeat(
    HeartbeatConfig::new()
      .with_ping_interval_ms(15)
      .with_pong_timeout_ms(40),
  );
  let timed_opts = WsClientOptions::mainnet().with_session_config(fast_hb);
  let timed_conn = MockWsConnector::new(vec![Ok(None), Ok(None)]);
  let mut timed_ws = SyncWsClient::connect(&timed_conn, &timed_opts).unwrap();
  assert_eq!(
    timed_ws.next_event(Some(Duration::from_millis(5))).unwrap(),
    Some(WsEvent::Connected)
  );
  thread::sleep(Duration::from_millis(25));
  // First tick after ping_interval_ms sends WsFrame::Ping(vec![]).
  assert!(
    timed_ws
      .next_event(Some(Duration::from_millis(1)))
      .unwrap()
      .is_none()
  );
  assert!(
    timed_ws
      .transport()
      .sent
      .contains(&WsFrame::Ping(Vec::new()))
  );
  assert!(timed_ws.next_timeout_delay().is_some());
  thread::sleep(Duration::from_millis(55));
  // Second tick after pong_timeout_ms triggers HeartbeatTimeout.
  let hb_err = timed_ws.next_event(None).unwrap_err();
  assert!(hb_err.is_heartbeat_timeout());
  assert_eq!(timed_ws.next_timeout_delay(), None);

  // Send & close transport errors on SyncWsClient.
  let err_conn = MockWsConnector::new(vec![]);
  let mut err_ws = SyncWsClient::connect(&err_conn, &WsClientOptions::mainnet()).unwrap();
  err_ws.transport_mut().fail_send = true;
  assert!(
    err_ws
      .send_cancel_all_orders(CancelAllOrdersRequest::new(SubAccountId::new(1)))
      .unwrap_err()
      .is_transport()
  );
  err_ws.transport_mut().fail_close = true;
  assert!(err_ws.close().unwrap_err().is_transport());
  let _ = err_ws.into_transport();

  // AsyncWsClient complete frame, RPC, and heartbeat coverage.
  let async_conn = MockWsConnector::new(vec![
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![7]))),
    Ok(Some(WsFrame::Binary(push1.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Text(push_gap.to_owned()))),
    Ok(Some(WsFrame::Text(order_rpc_resp))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Err(MockErr("async read boom")),
    Ok(None), // EOF -> Closed
  ]);
  let mut async_ws = block_on(AsyncWsClient::connect(
    &async_conn,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  assert_eq!(async_ws.endpoints().environment(), Environment::Mainnet);
  assert_eq!(async_ws.endpoint(), WsEndpoint::MarketDataFull);
  assert!(async_ws.next_timeout_delay().is_some());
  assert!(async_ws.session().is_connected());
  let _ = async_ws.session_mut();
  let _ = async_ws.transport_mut();

  let sel = WsSelector::Rate(WsRateSelector::new(
    InstrumentName::from("BTC_USDT_Perp"),
    500,
  ));
  assert!(
    block_on(async_ws.subscribe(WsStream::BookDelta, [sel.clone()]))
      .unwrap()
      .is_some()
  );
  assert!(
    block_on(async_ws.unsubscribe(WsStream::BookDelta, [sel]))
      .unwrap()
      .is_some()
  );
  assert!(
    block_on(async_ws.send_create_order(CreateOrderRequest::new(order)))
      .unwrap()
      .get()
      > 0
  );
  assert!(
    block_on(async_ws.send_cancel_order(
      CancelOrderRequest::new(SubAccountId::new(1)).with_order_id(OrderId::from("0x2")),
    ))
    .unwrap()
    .get()
      > 0
  );
  assert!(
    block_on(async_ws.send_cancel_all_orders(CancelAllOrdersRequest::new(SubAccountId::new(1))))
      .unwrap()
      .get()
      > 0
  );
  assert!(
    block_on(
      async_ws.send_cancel_on_disconnect(CancelOnDisconnectRequest::new(SubAccountId::new(1))),
    )
    .unwrap()
    .get()
      > 0
  );
  assert_eq!(block_on(async_ws.tick_timeout()).unwrap(), 0);

  assert_eq!(block_on(async_ws.next_event()).unwrap(), WsEvent::Connected);
  assert!(block_on(async_ws.next_event()).unwrap().is_push());
  assert!(async_ws.transport().sent.contains(&WsFrame::Pong(vec![7])));
  assert!(block_on(async_ws.next_event()).unwrap().is_sequence_gap());
  assert!(block_on(async_ws.next_event()).unwrap().is_push());
  assert!(
    block_on(async_ws.next_event())
      .unwrap()
      .is_rpc_order_response()
  );
  assert!(block_on(async_ws.next_event()).unwrap_err().is_protocol());
  assert!(block_on(async_ws.next_event()).unwrap_err().is_transport());
  assert!(block_on(async_ws.next_event()).unwrap_err().is_closed());
  block_on(async_ws.close()).unwrap();
  assert!(async_ws.into_transport().closed);

  // AsyncWsClient heartbeat Ping + HeartbeatTimeout via tick_timeout.
  let async_hb_conn = MockWsConnector::new(vec![]);
  let mut async_hb = block_on(AsyncWsClient::connect(&async_hb_conn, &timed_opts)).unwrap();
  thread::sleep(Duration::from_millis(25));
  assert_eq!(block_on(async_hb.tick_timeout()).unwrap(), 1);
  assert!(
    async_hb
      .transport()
      .sent
      .contains(&WsFrame::Ping(Vec::new()))
  );
  thread::sleep(Duration::from_millis(55));
  assert!(
    block_on(async_hb.tick_timeout())
      .unwrap_err()
      .is_heartbeat_timeout()
  );
}
