use super::VERSION;

#[test]
fn version_is_non_empty() {
  assert!(!VERSION.is_empty());
}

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
    EndpointOptions, Environment, HttpMethod, WsEvent,
    http::{market::GetCurrencies, trading::CancelOrder},
    network::{COOKIE_HEADER, SET_COOKIE_HEADER, X_GRVT_ACCOUNT_ID_HEADER},
  };
  use grvtcurl_types::{
    AccountId, EvmAddress, HexBytes32, InstrumentName, Nonce, OrderId, SubAccountId, TimestampMs,
    TimestampNs,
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
    http::{AsyncHttpClient, SyncHttpClient},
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

    let currencies = client.execute(&GetCurrencies).unwrap();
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
      .unwrap();
    assert_eq!(creds.gravity_cookie(), "secret-gravity-jwt");
    assert_eq!(creds.account_id().as_str(), "acc_main_001");

    let ack = client.execute(&cancel_op).unwrap();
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
    let async_creds = block_on(async_client.login_wallet(wallet_req)).unwrap();
    assert_eq!(async_creds.account_id().as_str(), "acc_async_02");
    assert!(block_on(async_client.execute(&cancel_op)).unwrap().ack());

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
