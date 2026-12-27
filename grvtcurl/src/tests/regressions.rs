use core::{
  fmt,
  future::Future,
  pin::Pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use grvtcurl_proto::{
  BookApplyOutcome, DecodeError, DefaultJsonCodec, HttpOperation, JsonCodec, L2BookState, WsEvent,
  WsOutbound, WsProtocolError, WsSession, WsSessionConfig,
  http::{
    account::{GetAllInitialLeverage, SetInitialLeverage},
    market::GetCurrencies,
    trading::{CancelAllOrders, CancelOnDisconnect, CancelOrder, CreateOrder},
    vault::SubmitVaultAction,
  },
};
use grvtcurl_types::{
  AccountId, ClientOrderId, Decimal, EvmAddress, InstrumentName, OrderId, SequenceNumber,
  SubAccountId, ThinVec, TimestampMs, VaultId,
  rest::{
    account::{
      GetAllInitialLeverageRequest, SetInitialLeverageRequest, SetInitialLeverageResponse,
    },
    market::OrderBook,
    trading::{
      AckResponse, CancelAllOrdersRequest, CancelOnDisconnectRequest, CancelOrderRequest,
      CreateOrderRequest, Order, OrderLeg, OrderMetadata,
    },
    transfer::{TransferResponse, WithdrawalResponse},
    vault::{VaultRedeemCancelRequest, VaultRequest},
  },
  ws::{WsBookSnapshotSelector, WsRateSelector, WsSelector, WsStream, WsSubAccountSelector},
};
use tidecurl_transport::{
  AsyncWsConnector, AsyncWsTransport, BoxWsFuture, ResolvedWsConnectOptions, SyncWsConnector,
  SyncWsTransport, WsFrame,
};

use crate::ws::{AsyncWsClient, SyncWsClient, WsClientOptions};

fn codec() -> DefaultJsonCodec {
  DefaultJsonCodec::default()
}

fn order_json(metadata: &str) -> String {
  r#"{
    "sub_account_id":"7","is_market":false,"time_in_force":"IMMEDIATE_OR_CANCEL",
    "post_only":true,"reduce_only":true,
    "legs":[{"instrument":"BTC_USDT_Perp","size":"0.001","limit_price":"50000.0","is_buying_asset":true}],
    "signature":{"signer":"0x1111111111111111111111111111111111111111",
      "r":"0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "s":"0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "v":27,"expiration":"1800000000000000000","nonce":1},
    "metadata":__METADATA__,"state":{"status":"OPEN"}
  }"#.replace("__METADATA__", metadata)
}

fn order(metadata: &str) -> Order {
  codec()
    .decode_slice(order_json(metadata).as_bytes())
    .unwrap()
}

fn outbound_text(session: &mut WsSession) -> String {
  match session.poll_outbound().unwrap() {
    WsOutbound::SendText(text) => text.as_str().to_owned(),
    other => panic!("expected text frame, got {other:?}"),
  }
}

fn connected() -> WsSession {
  let mut session = WsSession::new(WsSessionConfig::default());
  session.on_connected(0, &codec()).unwrap();
  assert_eq!(session.poll_event(), Some(WsEvent::Connected));
  session
}

#[test]
fn metadata_controls_survive_http_and_ws_encoding() {
  let examples: &[(&str, &[&str])] = &[
    (
      r#"{"client_order_id":"23","slippage_bps":800}"#,
      &[r#""slippage_bps":800"#],
    ),
    (
      r#"{"client_order_id":"23","is_ecn":true,"rfq_id":"0x1234567890abcdef","is_private":true}"#,
      &[
        r#""is_ecn":true"#,
        r#""rfq_id":"0x1234567890abcdef"#,
        r#""is_private":true"#,
      ],
    ),
    (
      r#"{"client_order_id":"23","slippage_bps":0,"is_ecn":false,"is_private":false}"#,
      &[
        r#""slippage_bps":0"#,
        r#""is_ecn":false"#,
        r#""is_private":false"#,
      ],
    ),
  ];
  for (metadata, fields) in examples {
    let trigger = r#""trigger":{"trigger_type":"STOP_LOSS","tpsl":{"trigger_by":"LAST","trigger_price":"49000","close_position":false}}"#;
    let with_trigger = metadata.replacen('}', &format!(",{trigger}}}"), 1);
    let request = CreateOrderRequest::new(order(&with_trigger));
    let encoded = CreateOrder::new(request.clone()).encode(&codec()).unwrap();
    let rest = core::str::from_utf8(encoded.body().as_bytes()).unwrap();
    let mut session = connected();
    session.send_create_order(request, &codec()).unwrap();
    let ws = outbound_text(&mut session);
    for text in [rest, ws.as_str()] {
      for field in *fields {
        assert!(text.contains(field), "missing {field} in {text}");
      }
      for field in [
        r#""client_order_id":"23""#,
        r#""is_buying_asset":true"#,
        r#""limit_price":"50000.0""#,
        r#""post_only":true"#,
        r#""reduce_only":true"#,
        r#""trigger_type":"STOP_LOSS""#,
        r#""trigger_price":"49000""#,
      ] {
        assert!(text.contains(field), "missing {field} in {text}");
      }
    }
  }
  let fresh = codec()
    .encode_vec(&OrderMetadata::new(ClientOrderId::from("23")))
    .unwrap();
  let fresh = core::str::from_utf8(&fresh).unwrap();
  for field in ["slippage_bps", "is_ecn", "rfq_id", "is_private"] {
    assert!(!fresh.contains(field));
  }
}

#[cfg(feature = "strict-serde")]
#[test]
fn strict_metadata_rejects_unrelated_fields() {
  let data = order_json(r#"{"client_order_id":"23","unexpected_field":1}"#);
  assert!(codec().decode_slice::<Order>(data.as_bytes()).is_err());
}

#[test]
fn create_validation_matches_http_and_ws_without_consuming_ids() {
  let plain = order(r#"{"client_order_id":"23"}"#);
  let address = EvmAddress::from_static("0x0000000000000000000000000000000000000001");
  let empty = plain
    .clone()
    .with_legs(ThinVec::from(Vec::<OrderLeg>::new()));
  let missing_fee = plain.clone().with_builder(address.clone());
  let negative_fee = missing_fee
    .clone()
    .with_builder_fee(Decimal::from_str_exact("-0.001").unwrap());
  assert!(missing_fee.has_builder());
  assert!(missing_fee.builder_fee_spec().is_none());
  let mut session = connected();
  for invalid in [empty, missing_fee, negative_fee] {
    let request = CreateOrderRequest::new(invalid);
    assert!(CreateOrder::new(request.clone()).encode(&codec()).is_err());
    assert!(matches!(
      session.send_create_order(request, &codec()),
      Err(WsProtocolError::Encode(_))
    ));
    assert!(session.poll_outbound().is_none());
  }
  let valid = CreateOrderRequest::new(plain.clone());
  assert!(CreateOrder::new(valid.clone()).encode(&codec()).is_ok());
  assert_eq!(session.send_create_order(valid, &codec()).unwrap().get(), 1);
  assert!(session.poll_outbound().is_some());
  for valid in [
    plain
      .clone()
      .with_builder(EvmAddress::from_static(EvmAddress::ZERO_STR)),
    plain
      .with_builder(address)
      .with_builder_fee(Decimal::from_str_exact("0.001").unwrap()),
  ] {
    let request = CreateOrderRequest::new(valid);
    assert!(CreateOrder::new(request.clone()).encode(&codec()).is_ok());
    assert!(session.send_create_order(request, &codec()).is_ok());
    assert!(session.poll_outbound().is_some());
  }
}

#[test]
fn cancel_validation_matches_http_and_ws_without_consuming_ids() {
  let sub = SubAccountId::new(7);
  let mut session = connected();
  let cases = [
    CancelOrderRequest::new(sub),
    CancelOrderRequest::new(sub)
      .with_client_order_id(ClientOrderId::from("23"))
      .with_time_to_live_ms(5001),
  ];
  for invalid in cases {
    assert!(CancelOrder::new(invalid.clone()).encode(&codec()).is_err());
    assert!(matches!(
      session.send_cancel_order(invalid, &codec()),
      Err(WsProtocolError::Encode(_))
    ));
    assert!(session.poll_outbound().is_none());
  }
  let valid = CancelOrderRequest::new(sub)
    .with_client_order_id(ClientOrderId::from("23"))
    .with_time_to_live_ms(5000);
  assert!(CancelOrder::new(valid.clone()).encode(&codec()).is_ok());
  assert_eq!(session.send_cancel_order(valid, &codec()).unwrap().get(), 1);
  assert!(session.poll_outbound().is_some());
}

#[test]
fn retry_metadata_does_not_authorize_new_cancellation_effects() {
  let sub = SubAccountId::new(7);
  let client_id = CancelOrder::new(
    CancelOrderRequest::new(sub)
      .with_client_order_id(ClientOrderId::from("23"))
      .with_time_to_live_ms(100),
  );
  let all = CancelAllOrders::new(CancelAllOrdersRequest::new(sub));
  let countdown = CancelOnDisconnect::new(
    CancelOnDisconnectRequest::new(sub).with_countdown_time(TimestampMs::new(120_000)),
  );
  let redemption = SubmitVaultAction::new(VaultRequest::RedeemCancel(
    VaultRedeemCancelRequest::new(AccountId::from("7"), VaultId::from("7")),
  ));
  assert!(!client_id.encode(&codec()).unwrap().idempotent());
  assert!(!all.encode(&codec()).unwrap().idempotent());
  assert!(!countdown.encode(&codec()).unwrap().idempotent());
  assert!(!redemption.encode(&codec()).unwrap().idempotent());
  let order_id = CancelOrder::new(CancelOrderRequest::new(sub).with_order_id(OrderId::from("0x1")));
  assert!(order_id.encode(&codec()).unwrap().idempotent());
  assert!(GetCurrencies.encode(&codec()).unwrap().idempotent());
}

#[test]
fn trade_ws_accepts_direct_and_nested_order_and_ack_results() {
  let mut session = connected();
  let first = session
    .send_cancel_order(
      CancelOrderRequest::new(SubAccountId::new(7)).with_order_id(OrderId::from("0x1")),
      &codec(),
    )
    .unwrap();
  assert_eq!(first.get(), 1);
  session.poll_outbound();
  let id = session
    .send_create_order(
      CreateOrderRequest::new(order(r#"{"client_order_id":"123"}"#)),
      &codec(),
    )
    .unwrap();
  assert_eq!(id.get(), 2);
  session.poll_outbound();
  let data = order_json(r#"{"client_order_id":"123"}"#);
  for result in [format!("{{\"result\":{data}}}"), data] {
    let frame = format!(r#"{{"jsonrpc":"2.0","id":2,"result":{result}}}"#);
    session.on_text(&frame, 0, &codec()).unwrap();
    match session.poll_event().unwrap() {
      WsEvent::RpcOrderResponse(response) => {
        assert_eq!(response.id().get(), 2);
        let result = response.result().unwrap();
        assert_eq!(result.metadata().client_order_id().as_str(), "123");
        assert!(result.state().unwrap().status().is_open());
      }
      other => panic!("expected order response, got {other:?}"),
    }
    assert!(session.poll_event().is_none());
  }
  for result in [r#"{"ack":false}"#, r#"{"result":{"ack":false}}"#] {
    let frame = format!(r#"{{"jsonrpc":"2.0","id":3,"result":{result}}}"#);
    session.on_text(&frame, 0, &codec()).unwrap();
    match session.poll_event().unwrap() {
      WsEvent::RpcAckResponse(response) => assert!(!response.result().unwrap().ack()),
      other => panic!("expected ack response, got {other:?}"),
    }
    assert!(session.poll_event().is_none());
  }
  session
    .on_text(
      r#"{"jsonrpc":"2.0","id":4,"error":{"code":1003,"message":"bad","status":400}}"#,
      0,
      &codec(),
    )
    .unwrap();
  assert!(matches!(
    session.poll_event(),
    Some(WsEvent::RpcError { .. })
  ));
  assert!(session.poll_event().is_none());
  assert!(
    session
      .on_text(r#"{"jsonrpc":"2.0","id":5,"result":{}}"#, 0, &codec())
      .is_err()
  );
  assert!(session.poll_event().is_none());
}

fn book(instrument: &str, price: &str, size: &str) -> OrderBook {
  let json = format!(
    r#"{{"event_time":"1","instrument":"{instrument}","bids":[{{"price":"{price}","size":"{size}","num_orders":1}}],"asks":[]}}"#
  );
  codec().decode_slice(json.as_bytes()).unwrap()
}

#[test]
fn decimal_strings_are_exact_and_do_not_delete_book_levels() {
  let tiny = "0.00000000000000000000000000001";
  assert!(Decimal::from_str_exact(tiny).is_err());
  let quoted = format!("\"{tiny}\"");
  assert!(codec().decode_slice::<Decimal>(quoted.as_bytes()).is_err());
  assert!(codec().decode_slice::<Decimal>(b"1").is_err());
  let exact = codec().decode_slice::<Decimal>(br#""1.2300""#).unwrap();
  assert_eq!(exact.scale(), 4);
  assert_eq!(
    codec().encode_vec(&exact).unwrap().as_slice(),
    br#""1.2300""#
  );

  let mut state = L2BookState::new(InstrumentName::from("BTC_USDT_Perp"));
  state.apply_snapshot(&book("BTC_USDT_Perp", "100", "2"), SequenceNumber::new(10));
  let invalid = format!(
    r#"{{"event_time":"2","instrument":"BTC_USDT_Perp","bids":[{{"price":"100","size":"{tiny}","num_orders":1}}],"asks":[]}}"#
  );
  assert!(
    codec()
      .decode_slice::<OrderBook>(invalid.as_bytes())
      .is_err()
  );
  assert_eq!(
    state.best_bid(),
    Some((Decimal::from(100_u32), Decimal::from(2_u32)))
  );
  assert_eq!(
    state.apply_delta(
      &book("BTC_USDT_Perp", "100", "0"),
      SequenceNumber::new(11),
      Some(SequenceNumber::new(10))
    ),
    BookApplyOutcome::AppliedDelta
  );
  assert_eq!(state.best_bid(), None);
}

#[test]
fn direct_book_updates_ignore_other_instruments_before_sequence_checks() {
  let mut state = L2BookState::new(InstrumentName::from("BTC_USDT_Perp"));
  state.apply_snapshot(
    &book("BTC_USDT_Perp", "50000", "2"),
    SequenceNumber::new(10),
  );
  let other = book("ETH_USDT_Perp", "3000", "3");
  state.apply_snapshot(&other, SequenceNumber::new(11));
  assert_eq!(state.last_sequence(), Some(SequenceNumber::new(10)));
  assert_eq!(
    state.best_bid(),
    Some((Decimal::from(50000_u32), Decimal::from(2_u32)))
  );
  for (sequence, previous) in [(11, Some(10)), (20, Some(19)), (0, None)] {
    assert_eq!(
      state.apply_delta(
        &other,
        SequenceNumber::new(sequence),
        previous.map(SequenceNumber::new)
      ),
      BookApplyOutcome::IgnoredOther
    );
    assert_eq!(state.last_sequence(), Some(SequenceNumber::new(10)));
    assert_eq!(
      state.best_bid(),
      Some((Decimal::from(50000_u32), Decimal::from(2_u32)))
    );
  }
  assert_eq!(
    state.apply_delta(
      &book("BTC_USDT_Perp", "50000", "3"),
      SequenceNumber::new(11),
      Some(SequenceNumber::new(10))
    ),
    BookApplyOutcome::AppliedDelta
  );
  assert_eq!(
    state.best_bid(),
    Some((Decimal::from(50000_u32), Decimal::from(3_u32)))
  );
}

#[test]
fn initial_leverage_accepts_documented_and_legacy_envelopes() {
  let sub = SubAccountId::new(7);
  let get = GetAllInitialLeverage::new(GetAllInitialLeverageRequest::new(sub));
  let rows = get.decode(200, br#"{"results":[{"instrument":"BTC_USDT_Perp","leverage":"10","min_leverage":"1","max_leverage":"50","margin_type":"ISOLATED"}]}"#, &codec()).unwrap();
  assert_eq!(rows.len(), 1);
  assert_eq!(rows[0].instrument().as_str(), "BTC_USDT_Perp");
  assert_eq!(rows[0].initial_leverage(), Decimal::TEN);
  assert_eq!(rows[0].min_leverage(), Some(Decimal::ONE));
  assert_eq!(rows[0].max_leverage(), Some(Decimal::from(50_u32)));
  let encoded = codec().encode_vec(&rows[0]).unwrap();
  assert!(
    core::str::from_utf8(&encoded)
      .unwrap()
      .contains(r#""margin_type":"ISOLATED""#)
  );
  assert!(
    get
      .decode(200, br#"{"results":[]}"#, &codec())
      .unwrap()
      .is_empty()
  );
  for body in [
    br#"{"results":[{"instrument":"BTC_USDT_Perp","leverage":"10"}]}"#.as_slice(),
    br#"{"result":[{"instrument":"BTC_USDT_Perp","initial_leverage":"10"}]}"#.as_slice(),
  ] {
    assert_eq!(
      get.decode(200, body, &codec()).unwrap()[0].initial_leverage(),
      Decimal::TEN
    );
  }
  let set = SetInitialLeverage::new(SetInitialLeverageRequest::new(
    sub,
    InstrumentName::from("BTC_USDT_Perp"),
    Decimal::TEN,
  ));
  for (body, expected) in [
    (br#"{"success":true}"#.as_slice(), true),
    (br#"{"success":false}"#.as_slice(), false),
    (br#"{"result":{"success":true}}"#.as_slice(), true),
    (br#"{"result":{"success":false}}"#.as_slice(), false),
  ] {
    assert_eq!(set.decode(200, body, &codec()).unwrap().success(), expected);
  }
  let error = br#"{"code":1006,"message":"rate limit exceeded","status":429}"#;
  assert!(matches!(
    get.decode(429, error, &codec()),
    Err(DecodeError::Api(_))
  ));
  assert!(matches!(
    set.decode(429, error, &codec()),
    Err(DecodeError::Api(_))
  ));
}

macro_rules! boolean_response_cases {
  ($ty:ty, $field:literal, $getter:ident) => {{
    for (wire, expected) in [
      ("true", true),
      ("false", false),
      ("\"true\"", true),
      ("\"false\"", false),
    ] {
      let body = format!("{{\"{}\":{wire}}}", $field);
      let response = codec().decode_slice::<$ty>(body.as_bytes()).unwrap();
      assert_eq!(response.$getter(), expected);
      let encoded = codec().encode_vec(&response).unwrap();
      let encoded = core::str::from_utf8(&encoded).unwrap();
      assert!(encoded.contains(&format!("\"{}\":{expected}", $field)));
    }
    for wire in ["1", "null", "\"yes\""] {
      let body = format!("{{\"{}\":{wire}}}", $field);
      assert!(codec().decode_slice::<$ty>(body.as_bytes()).is_err());
    }
    assert!(codec().decode_slice::<$ty>(b"{}").is_err());
  }};
}

#[test]
fn response_acknowledgements_accept_only_boolean_or_exact_string() {
  boolean_response_cases!(AckResponse, "ack", ack);
  boolean_response_cases!(TransferResponse, "ack", ack);
  boolean_response_cases!(WithdrawalResponse, "ack", ack);
  boolean_response_cases!(SetInitialLeverageResponse, "success", success);
  let transfer = codec()
    .decode_slice::<TransferResponse>(br#"{"ack":"true","tx_id":"1028403"}"#)
    .unwrap();
  assert!(transfer.ack());
  assert_eq!(transfer.tx_id(), Some("1028403"));
}

fn selector(instrument: &str, depth: u32) -> WsSelector {
  WsSelector::BookSnapshot(WsBookSnapshotSelector::new(
    InstrumentName::from(instrument),
    500,
    depth,
  ))
}

#[test]
fn reconnect_replays_only_latest_selector_for_each_primary() {
  let mut session = connected();
  let btc50 = selector("BTC_USDT_Perp", 50);
  let btc10 = selector("BTC_USDT_Perp", 10);
  let eth = selector("ETH_USDT_Perp", 10);
  assert_eq!(
    session
      .subscribe(WsStream::BookSnapshot, [btc50.clone(), eth], &codec())
      .unwrap()
      .unwrap()
      .get(),
    1
  );
  outbound_text(&mut session);
  session.on_text(r#"{"jsonrpc":"2.0","id":1,"method":"subscribe","result":{"stream":"v1.book.s","subs":["BTC_USDT_Perp@500-50","ETH_USDT_Perp@500-10"],"unsubs":[]}}"#, 0, &codec()).unwrap();
  assert!(matches!(
    session.poll_event(),
    Some(WsEvent::SubscribeAck(_))
  ));
  assert_eq!(
    session
      .subscribe(WsStream::BookSnapshot, [btc10], &codec())
      .unwrap()
      .unwrap()
      .get(),
    2
  );
  outbound_text(&mut session);
  session.on_text(r#"{"jsonrpc":"2.0","id":2,"method":"subscribe","result":{"stream":"v1.book.s","subs":["BTC_USDT_Perp@500-10"],"unsubs":["BTC_USDT_Perp@500-50"]}}"#, 0, &codec()).unwrap();
  assert!(matches!(
    session.poll_event(),
    Some(WsEvent::SubscribeAck(_))
  ));
  session.on_disconnected();
  session.on_connected(1, &codec()).unwrap();
  let replay = outbound_text(&mut session);
  assert!(replay.contains("BTC_USDT_Perp@500-10"));
  assert!(replay.contains("ETH_USDT_Perp@500-10"));
  assert!(!replay.contains("BTC_USDT_Perp@500-50"));
  assert!(session.poll_outbound().is_none());
  assert!(
    session
      .subscribe(WsStream::BookSnapshot, [btc50], &codec())
      .unwrap()
      .is_some()
  );
  assert!(outbound_text(&mut session).contains("BTC_USDT_Perp@500-50"));
}

#[test]
fn disconnected_and_batched_selector_replacements_are_deduplicated_by_stream() {
  let mut session = WsSession::new(WsSessionConfig::default());
  let other_stream = WsSelector::Rate(WsRateSelector::new(
    InstrumentName::from("BTC_USDT_Perp"),
    500,
  ));
  session
    .subscribe(WsStream::BookDelta, [other_stream], &codec())
    .unwrap();
  session
    .subscribe(
      WsStream::BookSnapshot,
      [
        selector("BTC_USDT_Perp", 50),
        selector("BTC_USDT_Perp", 10),
        selector("ETH_USDT_Perp", 10),
      ],
      &codec(),
    )
    .unwrap();
  assert_eq!(session.desired_subscriptions().len(), 3);
  session.on_connected(0, &codec()).unwrap();
  let frames = [outbound_text(&mut session), outbound_text(&mut session)];
  let book = frames.iter().find(|f| f.contains("v1.book.s")).unwrap();
  assert!(book.contains("BTC_USDT_Perp@500-10"));
  assert!(book.contains("ETH_USDT_Perp@500-10"));
  assert!(!book.contains("BTC_USDT_Perp@500-50"));
  assert!(
    frames
      .iter()
      .any(|f| f.contains("v1.book.d") && f.contains("BTC_USDT_Perp@500"))
  );
  assert!(session.poll_outbound().is_none());
}

#[test]
fn private_instrument_selectors_replay_together_while_public_depth_is_replaced() {
  let mut session = connected();
  let private = |instrument| {
    WsSelector::SubAccount(
      WsSubAccountSelector::new(SubAccountId::new(7))
        .with_instrument(InstrumentName::from(instrument)),
    )
  };
  session
    .subscribe(
      WsStream::Order,
      [private("BTC_USDT_Perp"), private("ETH_USDT_Perp")],
      &codec(),
    )
    .unwrap();
  let first_private = outbound_text(&mut session);
  assert!(first_private.contains("7-BTC_USDT_Perp"));
  assert!(first_private.contains("7-ETH_USDT_Perp"));

  session
    .subscribe(
      WsStream::BookSnapshot,
      [selector("BTC_USDT_Perp", 50), selector("BTC_USDT_Perp", 10)],
      &codec(),
    )
    .unwrap();
  let first_book = outbound_text(&mut session);
  assert!(first_book.contains("BTC_USDT_Perp@500-10"));
  assert!(!first_book.contains("BTC_USDT_Perp@500-50"));

  session.on_disconnected();
  session.on_connected(1, &codec()).unwrap();
  let replay = [outbound_text(&mut session), outbound_text(&mut session)];
  let private = replay
    .iter()
    .find(|frame| frame.contains("v1.order"))
    .unwrap();
  assert!(private.contains("7-BTC_USDT_Perp"));
  assert!(private.contains("7-ETH_USDT_Perp"));
  let book = replay
    .iter()
    .find(|frame| frame.contains("v1.book.s"))
    .unwrap();
  assert!(book.contains("BTC_USDT_Perp@500-10"));
  assert!(!book.contains("BTC_USDT_Perp@500-50"));
  assert!(session.poll_outbound().is_none());
}

#[test]
fn disconnect_discards_queued_mutations_but_keeps_subscriptions_and_events() {
  let mut session = WsSession::new(WsSessionConfig::default());
  session.on_connected(0, &codec()).unwrap();
  session
    .subscribe(
      WsStream::BookSnapshot,
      [selector("BTC_USDT_Perp", 10)],
      &codec(),
    )
    .unwrap();
  outbound_text(&mut session);
  for id in ["23", "24"] {
    session
      .send_cancel_order(
        CancelOrderRequest::new(SubAccountId::new(7)).with_client_order_id(ClientOrderId::from(id)),
        &codec(),
      )
      .unwrap();
  }
  session.on_disconnected();
  assert!(!session.is_connected());
  assert!(session.poll_outbound().is_none());
  assert_eq!(session.poll_event(), Some(WsEvent::Connected));
  assert_eq!(session.poll_event(), Some(WsEvent::Disconnected));
  session.on_connected(1, &codec()).unwrap();
  let replay = outbound_text(&mut session);
  assert!(replay.contains("BTC_USDT_Perp@500-10"));
  assert!(!replay.contains("cancel_order"));
  assert!(session.poll_outbound().is_none());
}

#[derive(Debug)]
struct WriteFailure;

impl fmt::Display for WriteFailure {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("write failed")
  }
}

impl std::error::Error for WriteFailure {}

#[derive(Debug, Default)]
struct FailFirstWrite {
  attempts: Vec<WsFrame>,
}

impl SyncWsTransport for FailFirstWrite {
  type Error = WriteFailure;

  fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
    self.attempts.push(frame);
    if self.attempts.len() == 1 {
      Err(WriteFailure)
    } else {
      Ok(())
    }
  }

  fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
    Ok(None)
  }

  fn close(&mut self) -> Result<(), Self::Error> {
    Ok(())
  }
}

impl AsyncWsTransport for FailFirstWrite {
  type Error = WriteFailure;

  fn send_frame(&mut self, frame: WsFrame) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let result = SyncWsTransport::send_frame(self, frame);
    Box::pin(async move { result })
  }

  fn read_frame(&mut self) -> BoxWsFuture<'_, Result<Option<WsFrame>, Self::Error>> {
    Box::pin(async { Ok(None) })
  }

  fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    Box::pin(async { Ok(()) })
  }
}

struct FailConnector;

impl SyncWsConnector for FailConnector {
  type Transport = FailFirstWrite;

  fn connect(&self, _options: &ResolvedWsConnectOptions) -> Result<Self::Transport, WriteFailure> {
    Ok(FailFirstWrite::default())
  }
}

impl AsyncWsConnector for FailConnector {
  type Transport = FailFirstWrite;

  fn connect<'a>(
    &'a self,
    _options: &'a ResolvedWsConnectOptions,
  ) -> BoxWsFuture<'a, Result<Self::Transport, WriteFailure>> {
    Box::pin(async { Ok(FailFirstWrite::default()) })
  }
}

fn block_on<F: Future>(future: F) -> F::Output {
  let mut context = Context::from_waker(Waker::noop());
  let mut future = Box::pin(future);
  loop {
    match Pin::as_mut(&mut future).poll(&mut context) {
      Poll::Ready(result) => return result,
      Poll::Pending => std::thread::yield_now(),
    }
  }
}

#[derive(Clone, Copy)]
enum FirstWrite {
  Cancel,
  Ping,
  Pong,
}

fn prepare_failed_write(session: &mut WsSession, first: FirstWrite) {
  session
    .subscribe(
      WsStream::BookSnapshot,
      [selector("BTC_USDT_Perp", 10)],
      &codec(),
    )
    .unwrap();
  outbound_text(session);
  session.on_text(r#"{"jsonrpc":"2.0","id":1,"method":"subscribe","result":{"stream":"v1.book.s","subs":["BTC_USDT_Perp@500-10"],"unsubs":[]}}"#, 0, &codec()).unwrap();
  match first {
    FirstWrite::Cancel => {}
    FirstWrite::Ping => session.tick(60_000),
    FirstWrite::Pong => session.on_ping(vec![9], 0),
  }
  for id in ["23", "24"] {
    session
      .send_cancel_order(
        CancelOrderRequest::new(SubAccountId::new(7)).with_client_order_id(ClientOrderId::from(id)),
        &codec(),
      )
      .unwrap();
  }
}

fn write_options() -> WsClientOptions {
  use grvtcurl_proto::ws::HeartbeatConfig;
  let heartbeat = HeartbeatConfig::new()
    .with_ping_interval_ms(60_000)
    .with_pong_timeout_ms(1_000);
  WsClientOptions::mainnet().with_session_config(WsSessionConfig::new().with_heartbeat(heartbeat))
}

fn check_retained_events_and_replay(session: &mut WsSession) {
  assert!(!session.is_connected());
  assert_eq!(session.desired_subscriptions().len(), 1);
  assert_eq!(session.poll_event(), Some(WsEvent::Connected));
  assert!(matches!(
    session.poll_event(),
    Some(WsEvent::SubscribeAck(_))
  ));
  assert_eq!(session.poll_event(), Some(WsEvent::Disconnected));
  session.on_connected(0, &codec()).unwrap();
  let replay = outbound_text(session);
  assert!(replay.contains("BTC_USDT_Perp@500-10"));
  assert!(!replay.contains("cancel_order"));
  assert!(session.poll_outbound().is_none());
}

fn sync_write_failure(first: FirstWrite) {
  let mut client = SyncWsClient::connect(&FailConnector, &write_options()).unwrap();
  prepare_failed_write(client.session_mut(), first);
  assert!(client.flush_outbound().is_err());
  let _ = client.flush_outbound();
  assert_eq!(client.transport().attempts.len(), 1);
  check_retained_events_and_replay(client.session_mut());
  assert!(client.next_timeout_delay().unwrap() > Duration::from_secs(10));
}

fn async_write_failure(first: FirstWrite) {
  let mut client = block_on(AsyncWsClient::connect(&FailConnector, &write_options())).unwrap();
  prepare_failed_write(client.session_mut(), first);
  assert!(block_on(client.flush_outbound()).is_err());
  let _ = block_on(client.flush_outbound());
  assert_eq!(client.transport().attempts.len(), 1);
  check_retained_events_and_replay(client.session_mut());
  assert!(client.next_timeout_delay().unwrap() > Duration::from_secs(10));
}

#[test]
fn sync_failed_cancel_drops_queued_work() {
  sync_write_failure(FirstWrite::Cancel);
}
#[test]
fn sync_failed_ping_drops_queued_work() {
  sync_write_failure(FirstWrite::Ping);
}
#[test]
fn sync_failed_pong_drops_queued_work() {
  sync_write_failure(FirstWrite::Pong);
}
#[test]
fn async_failed_cancel_drops_queued_work() {
  async_write_failure(FirstWrite::Cancel);
}
#[test]
fn async_failed_ping_drops_queued_work() {
  async_write_failure(FirstWrite::Ping);
}
#[test]
fn async_failed_pong_drops_queued_work() {
  async_write_failure(FirstWrite::Pong);
}
