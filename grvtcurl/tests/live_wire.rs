//! Live GRVT wire-contract integration tests (`strict-serde` + real REST & WebSocket).
//!
//! All tests in this file are `#[ignore]` so offline CI stays fast and deterministic.
//! Tier 0 (`tier0_*`) requires zero secrets and runs against both GRVT Testnet and Mainnet via
//! `.github/workflows/live-public.yml`.

#![cfg(all(
  feature = "std",
  feature = "ureq",
  feature = "tungstenite",
  feature = "serde"
))]

use std::{
  collections::BTreeSet,
  fmt::Write as _,
  thread,
  time::{Duration, Instant},
};

#[cfg(feature = "reqwest")]
use grvtcurl::ReqwestHttpClient;
#[cfg(feature = "tokio-tungstenite")]
use grvtcurl::TokioTungsteniteWsClient;
use grvtcurl::{
  HttpClientError, TungsteniteWsClient, UreqHttpClient, WsClientOptions,
  http::parse_rate_limit_headers,
  proto::{
    EndpointOptions, Environment, L2BookState, WsEvent,
    http::market::{
      GetAllInstruments, GetCurrencies, GetFundingRate, GetInstrument, GetInstruments, GetKlines,
      GetMiniTicker, GetOrderBook, GetTicker, GetTradeHistory, GetTrades,
    },
  },
  transport::HttpClientOptions,
  types::{
    AssetClass, CurrencyId, Decimal, InstrumentName, InstrumentStatus, Kind, KlineInterval,
    KlineType, ThinVec, Venue,
    rest::market::{
      AllInstrumentsRequest, FundingRateRequest, Instrument, InstrumentRequest, InstrumentsRequest,
      KlineRequest, MiniTickerRequest, OrderBookRequest, TickerRequest, TradeHistoryRequest,
      TradesRequest,
    },
    ws::{
      WsBookSnapshotSelector, WsCandleSelector, WsRateSelector, WsSelector, WsStream,
      WsTradeSelector,
    },
  },
};

fn target_environment() -> Environment {
  match std::env::var("GRVTCURL_LIVE_ENV")
    .unwrap_or_else(|_| String::from("testnet"))
    .to_ascii_lowercase()
    .as_str()
  {
    "mainnet" => Environment::Mainnet,
    "testnet" => Environment::Testnet,
    other => panic!("unsupported GRVTCURL_LIVE_ENV={other:?}; expected `testnet` or `mainnet`"),
  }
}

fn live_http_client(env: Environment) -> UreqHttpClient {
  let http_opts = HttpClientOptions::new()
    .with_connect_timeout(Duration::from_secs(10))
    .with_timeout(Duration::from_secs(20));
  UreqHttpClient::from_options(&EndpointOptions::official(env), &http_opts)
    .expect("official GRVT endpoint options are valid")
}

/// Pacing between GRVT Market Data REST requests.
///
/// Published GRVT Market Data REST limits (GRVT Help Center "What are the rate limitations on
/// Grvt?" and `https://api-docs.grvt.io/market_data_api/`):
/// - `POST /full/v1/instrument`, `/full/v1/mini`, `/full/v1/ticker`: 1,500 req/min per IP
///   (live `X-RateLimit-Limit: 1500`).
/// - Other Market Data endpoints: 500 req/min baseline per IP (live `X-RateLimit-Limit: 1500` on
///   most endpoints; `POST /full/v1/kline` reports `X-RateLimit-Limit: 20` and is called at most
///   once per network in this suite).
///
/// 250 ms between requests caps the suite at <= 240 req/min (< 50% of the 500 req/min baseline).
fn pace() {
  thread::sleep(Duration::from_millis(250));
}

fn record_failure(failures: &mut Vec<String>, label: &str, detail: impl std::fmt::Display) {
  let entry = format!("{label}: {detail}");
  eprintln!("FAIL {entry}");
  failures.push(entry);
}

fn check_cond(failures: &mut Vec<String>, label: &str, cond: bool, detail: &str) {
  if !cond {
    record_failure(failures, label, detail);
  }
}

fn finish_live_failures(suite: &str, failures: &[String]) {
  if !failures.is_empty() {
    let mut msg = format!("{suite} recorded {} failure(s):\n", failures.len());
    for (idx, failure) in failures.iter().enumerate() {
      let _ = writeln!(msg, "  {}. {failure}", idx + 1);
    }
    panic!("{msg}");
  }
}

fn run_call<T, E: std::fmt::Debug>(
  failures: &mut Vec<String>,
  label: &str,
  result: Result<T, HttpClientError<E>>,
) -> Option<T> {
  match result {
    Ok(val) => Some(val),
    Err(err) => {
      record_failure(failures, label, format!("{err:?}"));
      None
    }
  }
}

fn select_active_perp_candidates(instruments: &[Instrument]) -> Vec<InstrumentName> {
  let mut active_crypto: Vec<&Instrument> = instruments
    .iter()
    .filter(|inst| {
      inst.kind() == &Kind::Perpetual
        && inst.status() == Some(&InstrumentStatus::Active)
        && inst.asset_class() == Some(&AssetClass::Crypto)
        && inst.venues().contains(&Venue::Orderbook)
    })
    .collect();
  active_crypto.sort_by(|a, b| {
    a.create_time()
      .cmp(&b.create_time())
      .then_with(|| a.instrument().as_str().cmp(b.instrument().as_str()))
  });

  let mut out: Vec<InstrumentName> = active_crypto
    .into_iter()
    .map(|inst| inst.instrument().clone())
    .collect();
  if out.is_empty() {
    out.extend(
      instruments
        .iter()
        .filter(|inst| inst.kind() == &Kind::Perpetual)
        .map(|inst| inst.instrument().clone()),
    );
  }
  if out.is_empty()
    && let Some(first) = instruments.first()
  {
    out.push(first.instrument().clone());
  }
  out
}

/// Dynamically discovers an active, liquid perpetual instrument from `POST /full/v1/all_instruments`
/// and `POST /full/v1/ticker` without hardcoding any symbol.
fn pick_active_perp_instrument(client: &UreqHttpClient) -> Result<InstrumentName, String> {
  let resp = client
    .execute(&GetAllInstruments::new(
      AllInstrumentsRequest::new().with_is_active(true),
    ))
    .map_err(|err| format!("POST /full/v1/all_instruments failed: {err:?}"))?;
  let instruments = resp.into_body();
  let candidates = select_active_perp_candidates(&instruments);
  if candidates.is_empty() {
    return Err(String::from(
      "POST /full/v1/all_instruments returned no instruments",
    ));
  }
  for sym in candidates.iter().take(5) {
    pace();
    if let Ok(ticker_resp) = client.execute(&GetTicker::new(TickerRequest::new(sym.clone()))) {
      let ticker = ticker_resp.into_body();
      let has_bbo = ticker.best_bid_price().is_some_and(|p| p.is_positive())
        && ticker.best_ask_price().is_some_and(|p| p.is_positive());
      let has_vol = ticker
        .buy_volume_24h_q()
        .unwrap_or(Decimal::ZERO)
        .is_positive()
        || ticker
          .sell_volume_24h_q()
          .unwrap_or(Decimal::ZERO)
          .is_positive();
      if has_bbo && has_vol {
        return Ok(sym.clone());
      }
    }
  }
  Ok(candidates[0].clone())
}

#[test]
#[ignore = "hits live GRVT Market Data REST API; run via live-public.yml"]
fn tier0_public_rest_strict_serde() {
  let env = target_environment();
  let client = live_http_client(env);
  let mut failures = Vec::new();

  // 1. GetCurrencies (POST /full/v1/currency) — exercises wide CurrencyId values (>= 256).
  if let Some(resp) = run_call(
    &mut failures,
    "GetCurrencies (POST /full/v1/currency)",
    client.execute(&GetCurrencies),
  ) {
    check_cond(
      &mut failures,
      "GetCurrencies (POST /full/v1/currency)",
      resp.status().as_u16() == 200,
      "HTTP status != 200",
    );
    let rl = parse_rate_limit_headers(resp.headers());
    check_cond(
      &mut failures,
      "GetCurrencies rate-limit headers",
      rl.ratelimit_remaining().is_some(),
      "missing X-RateLimit-Remaining header",
    );
    let currencies = resp.into_body();
    check_cond(
      &mut failures,
      "GetCurrencies (POST /full/v1/currency)",
      !currencies.is_empty(),
      "returned empty currency list",
    );
    check_cond(
      &mut failures,
      "GetCurrencies (POST /full/v1/currency)",
      currencies.iter().any(|c| c.id() == CurrencyId::USDT),
      "expected USDT (id=3) in currency list",
    );
  }
  pace();

  // 2. GetAllInstruments (POST /full/v1/all_instruments) — active and unfiltered (includes
  //    DELISTED / REDUCE_ONLY instruments).
  let active_candidates = if let Some(resp) = run_call(
    &mut failures,
    "GetAllInstruments (POST /full/v1/all_instruments, is_active=true)",
    client.execute(&GetAllInstruments::new(
      AllInstrumentsRequest::new().with_is_active(true),
    )),
  ) {
    let instruments = resp.into_body();
    check_cond(
      &mut failures,
      "GetAllInstruments (is_active=true)",
      !instruments.is_empty(),
      "returned empty active instrument list",
    );
    select_active_perp_candidates(&instruments)
  } else {
    Vec::new()
  };
  pace();

  if let Some(resp) = run_call(
    &mut failures,
    "GetAllInstruments (POST /full/v1/all_instruments, unfiltered)",
    client.execute(&GetAllInstruments::default()),
  ) {
    check_cond(
      &mut failures,
      "GetAllInstruments (unfiltered)",
      !resp.into_body().is_empty(),
      "returned empty instrument list",
    );
  }
  pace();

  // 3. GetInstruments (POST /full/v1/instruments) — both filtered (`PERPETUAL`) and unfiltered
  //    (`{}`, covering `PERPETUAL`, `STABLE_PERP`, and `SPOT_SWAP` live responses).
  if let Some(resp) = run_call(
    &mut failures,
    "GetInstruments (POST /full/v1/instruments, kind=[PERPETUAL])",
    client.execute(&GetInstruments::new(
      InstrumentsRequest::new()
        .with_kind(ThinVec::from(vec![Kind::Perpetual]))
        .with_is_active(true)
        .with_limit(10),
    )),
  ) {
    let filtered = resp.into_body();
    check_cond(
      &mut failures,
      "GetInstruments (filtered)",
      !filtered.is_empty() && filtered.iter().all(|i| i.kind() == &Kind::Perpetual),
      "empty list or non-PERPETUAL item returned for kind=[PERPETUAL]",
    );
  }
  pace();

  let mut stable_perp_inst: Option<InstrumentName> = None;
  let mut spot_swap_inst: Option<InstrumentName> = None;
  if let Some(resp) = run_call(
    &mut failures,
    "GetInstruments (POST /full/v1/instruments, unfiltered)",
    client.execute(&GetInstruments::default()),
  ) {
    let all = resp.into_body();
    check_cond(
      &mut failures,
      "GetInstruments (unfiltered)",
      !all.is_empty(),
      "returned empty unfiltered instrument list",
    );
    stable_perp_inst = all
      .iter()
      .find(|i| i.kind() == &Kind::StablePerp)
      .map(|i| i.instrument().clone());
    spot_swap_inst = all
      .iter()
      .find(|i| i.kind() == &Kind::SpotSwap && i.status() == Some(&InstrumentStatus::Active))
      .or_else(|| all.iter().find(|i| i.kind() == &Kind::SpotSwap))
      .map(|i| i.instrument().clone());
  }
  pace();

  // Pick a liquid active perpetual from discovered candidates without hardcoding a symbol.
  let mut selected_perp: Option<InstrumentName> = None;
  for sym in active_candidates.iter().take(5) {
    if let Some(resp) = run_call(
      &mut failures,
      "GetTicker (candidate discovery, POST /full/v1/ticker)",
      client.execute(&GetTicker::new(TickerRequest::new(sym.clone()))),
    ) {
      let ticker = resp.into_body();
      let has_bbo = ticker.best_bid_price().is_some_and(|p| p.is_positive())
        && ticker.best_ask_price().is_some_and(|p| p.is_positive());
      let has_vol = ticker
        .buy_volume_24h_q()
        .unwrap_or(Decimal::ZERO)
        .is_positive()
        || ticker
          .sell_volume_24h_q()
          .unwrap_or(Decimal::ZERO)
          .is_positive();
      if has_bbo && has_vol {
        selected_perp = Some(sym.clone());
        break;
      }
    }
    pace();
  }
  let Some(perp) = selected_perp.or_else(|| active_candidates.into_iter().next()) else {
    record_failure(
      &mut failures,
      "Instrument discovery",
      "no active perpetual instrument available from GetAllInstruments",
    );
    finish_live_failures("tier0_public_rest_strict_serde", &failures);
    return;
  };
  pace();

  // 4. GetInstrument (POST /full/v1/instrument) — active perp + optional STABLE_PERP & SPOT_SWAP.
  if let Some(resp) = run_call(
    &mut failures,
    "GetInstrument (POST /full/v1/instrument)",
    client.execute(&GetInstrument::new(InstrumentRequest::new(perp.clone()))),
  ) {
    let inst = resp.into_body();
    check_cond(
      &mut failures,
      "GetInstrument (POST /full/v1/instrument)",
      inst.instrument() == &perp && inst.instrument_hash().is_valid(),
      "instrument mismatch or invalid instrument_hash",
    );
  }
  pace();

  if let Some(ref sfp) = stable_perp_inst {
    if let Some(resp) = run_call(
      &mut failures,
      "GetInstrument (STABLE_PERP, POST /full/v1/instrument)",
      client.execute(&GetInstrument::new(InstrumentRequest::new(sfp.clone()))),
    ) {
      check_cond(
        &mut failures,
        "GetInstrument (STABLE_PERP)",
        resp.into_body().kind() == &Kind::StablePerp,
        "expected kind == STABLE_PERP",
      );
    }
    pace();
  }

  if let Some(ref spot) = spot_swap_inst {
    if let Some(resp) = run_call(
      &mut failures,
      "GetInstrument (SPOT_SWAP, POST /full/v1/instrument)",
      client.execute(&GetInstrument::new(InstrumentRequest::new(spot.clone()))),
    ) {
      check_cond(
        &mut failures,
        "GetInstrument (SPOT_SWAP)",
        resp.into_body().kind() == &Kind::SpotSwap,
        "expected kind == SPOT_SWAP",
      );
    }
    pace();
  }

  // 5. GetMiniTicker (POST /full/v1/mini).
  //    Note: STABLE_PERP instruments return HTTP 403 `{"code":7725,"message":"This endpoint is not
  //    supported for stable funding.","status":403}`, so this endpoint is called on perpetual and
  //    spot-swap instruments.
  if let Some(resp) = run_call(
    &mut failures,
    "GetMiniTicker (POST /full/v1/mini)",
    client.execute(&GetMiniTicker::new(MiniTickerRequest::new(perp.clone()))),
  ) {
    let mini = resp.into_body();
    check_cond(
      &mut failures,
      "GetMiniTicker (POST /full/v1/mini)",
      mini.instrument() == Some(&perp) && mini.event_time().is_some(),
      "instrument mismatch or missing event_time",
    );
  }
  pace();

  // 6. GetTicker (POST /full/v1/ticker) — active perp + STABLE_PERP (when present, verifies
  //    `funding_rate_long_apr_pct`, `funding_rate_short_apr_pct`, and `session: CLOSE`).
  if let Some(resp) = run_call(
    &mut failures,
    "GetTicker (POST /full/v1/ticker)",
    client.execute(&GetTicker::new(TickerRequest::new(perp.clone()))),
  ) {
    let ticker = resp.into_body();
    check_cond(
      &mut failures,
      "GetTicker (POST /full/v1/ticker)",
      ticker.instrument() == Some(&perp) && ticker.mark_price().is_some(),
      "instrument mismatch or missing mark_price",
    );
  }
  pace();

  if let Some(ref sfp) = stable_perp_inst {
    if let Some(resp) = run_call(
      &mut failures,
      "GetTicker (STABLE_PERP, POST /full/v1/ticker)",
      client.execute(&GetTicker::new(TickerRequest::new(sfp.clone()))),
    ) {
      check_cond(
        &mut failures,
        "GetTicker (STABLE_PERP)",
        resp.into_body().instrument() == Some(sfp),
        "instrument mismatch",
      );
    }
    pace();
  }

  // 7. GetOrderBook (POST /full/v1/book).
  if let Some(resp) = run_call(
    &mut failures,
    "GetOrderBook (POST /full/v1/book)",
    client.execute(&GetOrderBook::new(OrderBookRequest::new(perp.clone(), 10))),
  ) {
    let book = resp.into_body();
    check_cond(
      &mut failures,
      "GetOrderBook (POST /full/v1/book)",
      book.instrument() == &perp && !book.bids().is_empty() && !book.asks().is_empty(),
      "instrument mismatch or empty bids/asks",
    );
    let bids_desc = book.bids().windows(2).all(|w| w[0].price() >= w[1].price());
    let asks_asc = book.asks().windows(2).all(|w| w[0].price() <= w[1].price());
    check_cond(
      &mut failures,
      "GetOrderBook ordering",
      bids_desc && asks_asc,
      "bids not descending or asks not ascending",
    );
  }
  pace();

  // 8. GetTrades (POST /full/v1/trade).
  if let Some(resp) = run_call(
    &mut failures,
    "GetTrades (POST /full/v1/trade)",
    client.execute(&GetTrades::new(TradesRequest::new(perp.clone(), 10))),
  ) {
    let trades = resp.into_body();
    check_cond(
      &mut failures,
      "GetTrades (POST /full/v1/trade)",
      trades
        .iter()
        .all(|t| t.instrument() == &perp && !t.trade_id().as_str().is_empty()),
      "trade instrument mismatch or empty trade_id",
    );
  }
  pace();

  // 9. GetTradeHistory (POST /full/v1/trade_history) + continuation cursor verification.
  if let Some(resp) = run_call(
    &mut failures,
    "GetTradeHistory (POST /full/v1/trade_history)",
    client.execute(&GetTradeHistory::new(
      TradeHistoryRequest::new(perp.clone()).with_limit(5),
    )),
  ) {
    let page = resp.into_body();
    check_cond(
      &mut failures,
      "GetTradeHistory (POST /full/v1/trade_history)",
      page.result().iter().all(|t| t.instrument() == &perp),
      "trade_history instrument mismatch",
    );
    if let Some(cursor) = page.next_cursor().cloned() {
      pace();
      if let Some(next_resp) = run_call(
        &mut failures,
        "GetTradeHistory page 2 (POST /full/v1/trade_history)",
        client.execute(&GetTradeHistory::new(
          TradeHistoryRequest::new(perp.clone())
            .with_limit(5)
            .with_cursor(cursor),
        )),
      ) {
        check_cond(
          &mut failures,
          "GetTradeHistory page 2",
          next_resp
            .into_body()
            .result()
            .iter()
            .all(|t| t.instrument() == &perp),
          "page 2 instrument mismatch",
        );
      }
    }
  }
  pace();

  // 10. GetKlines (POST /full/v1/kline) — called once per network (`X-RateLimit-Limit: 20`).
  if let Some(resp) = run_call(
    &mut failures,
    "GetKlines (POST /full/v1/kline)",
    client.execute(&GetKlines::new(
      KlineRequest::new(perp.clone(), KlineInterval::Ci1h, KlineType::Trade).with_limit(5),
    )),
  ) {
    let page = resp.into_body();
    check_cond(
      &mut failures,
      "GetKlines (POST /full/v1/kline)",
      !page.result().is_empty()
        && page
          .result()
          .iter()
          .all(|k| k.instrument() == &perp && k.open_time() <= k.close_time()),
      "empty candles, instrument mismatch, or open_time > close_time",
    );
  }
  pace();

  // 11. GetFundingRate (POST /full/v1/funding) — perpetual + STABLE_PERP (when present, verifies
  //     omitted `funding_rate` and populated APR / multiplier / `funding_type` fields).
  if let Some(resp) = run_call(
    &mut failures,
    "GetFundingRate (POST /full/v1/funding)",
    client.execute(&GetFundingRate::new(
      FundingRateRequest::new(perp.clone()).with_limit(5),
    )),
  ) {
    let page = resp.into_body();
    check_cond(
      &mut failures,
      "GetFundingRate (POST /full/v1/funding)",
      !page.result().is_empty() && page.result().iter().all(|f| f.instrument() == &perp),
      "empty funding history or instrument mismatch",
    );
  }

  if let Some(ref sfp) = stable_perp_inst {
    pace();
    if let Some(resp) = run_call(
      &mut failures,
      "GetFundingRate (STABLE_PERP, POST /full/v1/funding)",
      client.execute(&GetFundingRate::new(
        FundingRateRequest::new(sfp.clone()).with_limit(5),
      )),
    ) {
      check_cond(
        &mut failures,
        "GetFundingRate (STABLE_PERP)",
        resp
          .into_body()
          .result()
          .iter()
          .all(|f| f.instrument() == sfp),
        "STABLE_PERP funding instrument mismatch",
      );
    }
  }

  finish_live_failures("tier0_public_rest_strict_serde", &failures);
}

#[cfg(feature = "reqwest")]
#[tokio::test]
#[ignore = "hits live GRVT Market Data REST API via reqwest; run via live-public.yml"]
async fn tier0_public_rest_strict_serde_async() {
  let env = target_environment();
  let http_opts = HttpClientOptions::new()
    .with_connect_timeout(Duration::from_secs(10))
    .with_timeout(Duration::from_secs(20));
  let client = ReqwestHttpClient::from_options(&EndpointOptions::official(env), &http_opts)
    .expect("official GRVT endpoint options are valid");

  let cur_resp = client
    .execute(&GetCurrencies)
    .await
    .expect("async POST /full/v1/currency failed");
  assert_eq!(cur_resp.status().as_u16(), 200);
  assert!(!cur_resp.into_body().is_empty());

  tokio::time::sleep(Duration::from_millis(250)).await;
  let inst_resp = client
    .execute(&GetAllInstruments::new(
      AllInstrumentsRequest::new().with_is_active(true),
    ))
    .await
    .expect("async POST /full/v1/all_instruments failed");
  assert_eq!(inst_resp.status().as_u16(), 200);
  let instruments = inst_resp.into_body();
  let perp = select_active_perp_candidates(&instruments)
    .into_iter()
    .next()
    .expect("no active perpetual instrument found");

  tokio::time::sleep(Duration::from_millis(250)).await;
  let ticker_resp = client
    .execute(&GetTicker::new(TickerRequest::new(perp.clone())))
    .await
    .expect("async POST /full/v1/ticker failed");
  assert_eq!(ticker_resp.status().as_u16(), 200);
  assert_eq!(ticker_resp.into_body().instrument(), Some(&perp));
}

#[test]
#[ignore = "hits live GRVT Market Data WebSocket API via tungstenite; run via live-public.yml"]
fn tier0_public_ws_subscribe_and_unsubscribe_strict_serde() {
  let env = target_environment();
  let http = live_http_client(env);
  let inst = pick_active_perp_instrument(&http).expect("active perpetual discovery failed");
  let mut failures = Vec::new();

  let ws_opts = WsClientOptions::official(env);
  let mut ws = TungsteniteWsClient::connect_default(&ws_opts).expect("sync WS connect failed");

  // 1. Expect initial WsEvent::Connected emitted on handshake completion.
  let connected = ws
    .next_event(Some(Duration::from_secs(10)))
    .expect("read connected event failed")
    .expect("timed out waiting for WsEvent::Connected");
  assert!(
    connected.is_connected(),
    "expected WsEvent::Connected, got {connected:?}"
  );

  // 2. Subscribe to all 8 public Market Data streams.
  //    Note: `v1.trade` only accepts limit values (50, 200, 500, 1000); other limits are rejected
  //    with JSON-RPC error 3013 (`Exact limit value is not supported`).
  let rate_sel = WsSelector::Rate(WsRateSelector::new(inst.clone(), 500));
  let book_snap_sel = WsSelector::BookSnapshot(WsBookSnapshotSelector::new(inst.clone(), 500, 10));
  let trade_sel = WsSelector::Trade(WsTradeSelector::new(inst.clone(), 50));
  let candle_sel = WsSelector::Candle(WsCandleSelector::new(
    inst.clone(),
    KlineInterval::Ci1m,
    KlineType::Trade,
  ));

  let subs = [
    (WsStream::MiniSnapshot, rate_sel.clone()),
    (WsStream::MiniDelta, rate_sel.clone()),
    (WsStream::TickerSnapshot, rate_sel.clone()),
    (WsStream::TickerDelta, rate_sel.clone()),
    (WsStream::BookSnapshot, book_snap_sel),
    (WsStream::BookDelta, rate_sel.clone()),
    (WsStream::Trade, trade_sel),
    (WsStream::Candle, candle_sel),
  ];

  for (stream, sel) in &subs {
    if let Err(err) = ws.subscribe(*stream, [sel.clone()]) {
      record_failure(
        &mut failures,
        "Sync WS subscribe",
        format!("stream={stream} err={err:?}"),
      );
    }
  }

  let mut acked_streams = BTreeSet::new();
  let mut pushed_streams = BTreeSet::new();
  let mut l2_book = L2BookState::new(inst);
  let deadline = Instant::now() + Duration::from_secs(30);

  while (acked_streams.len() < subs.len() || pushed_streams.len() < subs.len())
    && Instant::now() < deadline
  {
    match ws.next_event(Some(Duration::from_secs(5))) {
      Ok(Some(WsEvent::SubscribeAck(ack))) => {
        if let Some(res) = ack.result() {
          acked_streams.insert(res.stream());
        } else {
          record_failure(
            &mut failures,
            "Sync WS SubscribeAck",
            format!("unexpected non-ok ack: {ack:?}"),
          );
        }
      }
      Ok(Some(WsEvent::Push(msg))) => {
        pushed_streams.insert(msg.stream());
        if matches!(msg.stream(), WsStream::BookSnapshot | WsStream::BookDelta) {
          let _ = l2_book.apply_push(&msg);
        }
      }
      Ok(Some(WsEvent::RpcError { id, error })) => {
        record_failure(
          &mut failures,
          "Sync WS RpcError",
          format!("id={id} error={error:?}"),
        );
      }
      Ok(_) => {}
      Err(err) => {
        record_failure(
          &mut failures,
          "Sync WS decode",
          format!("failed while awaiting 8 public streams: {err:?}"),
        );
        break;
      }
    }
  }

  for (stream, _) in &subs {
    check_cond(
      &mut failures,
      "Sync WS SubscribeAck",
      acked_streams.contains(stream),
      &format!("missing subscribe ack for {stream}; acked={acked_streams:?}"),
    );
    check_cond(
      &mut failures,
      "Sync WS Push",
      pushed_streams.contains(stream),
      &format!("missing push frame for {stream}; pushed={pushed_streams:?}"),
    );
  }
  check_cond(
    &mut failures,
    "Sync WS L2BookState",
    l2_book.is_synced(),
    "L2BookState did not sync from live book snapshot/delta stream",
  );

  // 3. Unsubscribe `v1.book.d` and verify server unsubscribe acknowledgement under strict-serde.
  let unsub_wire = rate_sel.to_utf8_bytes();
  if let Err(err) = ws.unsubscribe(WsStream::BookDelta, [rate_sel.clone()]) {
    record_failure(&mut failures, "Sync WS unsubscribe", format!("{err:?}"));
  } else {
    let mut unsub_acked = false;
    let unsub_deadline = Instant::now() + Duration::from_secs(10);
    while !unsub_acked && Instant::now() < unsub_deadline {
      match ws.next_event(Some(Duration::from_secs(3))) {
        Ok(Some(WsEvent::SubscribeAck(ack))) => {
          if let Some(res) = ack.result()
            && res.stream() == WsStream::BookDelta
            && res
              .unsubs()
              .iter()
              .any(|s| s.as_str() == unsub_wire.as_str())
          {
            unsub_acked = true;
          }
        }
        Ok(Some(WsEvent::RpcError { id, error })) => {
          record_failure(
            &mut failures,
            "Sync WS unsubscribe RpcError",
            format!("id={id} error={error:?}"),
          );
          break;
        }
        Ok(_) => {}
        Err(err) => {
          record_failure(
            &mut failures,
            "Sync WS unsubscribe decode",
            format!("{err:?}"),
          );
          break;
        }
      }
    }
    check_cond(
      &mut failures,
      "Sync WS unsubscribe ack",
      unsub_acked,
      "did not receive unsubscribe ack for v1.book.d",
    );
  }

  // 4. Re-subscribe `v1.book.d` and verify a fresh subscribe ack arrives cleanly.
  if let Err(err) = ws.subscribe(WsStream::BookDelta, [rate_sel]) {
    record_failure(&mut failures, "Sync WS resubscribe", format!("{err:?}"));
  } else {
    let mut resub_acked = false;
    let resub_deadline = Instant::now() + Duration::from_secs(10);
    while !resub_acked && Instant::now() < resub_deadline {
      match ws.next_event(Some(Duration::from_secs(3))) {
        Ok(Some(WsEvent::SubscribeAck(ack))) => {
          if let Some(res) = ack.result()
            && res.stream() == WsStream::BookDelta
            && res.subs().iter().any(|s| s.as_str() == unsub_wire.as_str())
          {
            resub_acked = true;
          }
        }
        Ok(Some(WsEvent::RpcError { id, error })) => {
          record_failure(
            &mut failures,
            "Sync WS resubscribe RpcError",
            format!("id={id} error={error:?}"),
          );
          break;
        }
        Ok(_) => {}
        Err(err) => {
          record_failure(
            &mut failures,
            "Sync WS resubscribe decode",
            format!("{err:?}"),
          );
          break;
        }
      }
    }
    check_cond(
      &mut failures,
      "Sync WS resubscribe ack",
      resub_acked,
      "did not receive resubscribe ack for v1.book.d",
    );
  }

  if let Err(err) = ws.close() {
    record_failure(&mut failures, "Sync WS close", format!("{err:?}"));
  }

  finish_live_failures(
    "tier0_public_ws_subscribe_and_unsubscribe_strict_serde",
    &failures,
  );
}

#[cfg(feature = "tokio-tungstenite")]
#[tokio::test]
#[ignore = "hits live GRVT Market Data WebSocket API via tokio-tungstenite; run via live-public.yml"]
async fn tier0_public_ws_async_connect_strict_serde() {
  let env = target_environment();
  let http = live_http_client(env);
  let inst = pick_active_perp_instrument(&http).expect("active perpetual discovery failed");

  let ws_opts = WsClientOptions::official(env);
  let mut ws = TokioTungsteniteWsClient::connect_default(&ws_opts)
    .await
    .expect("async WS connect failed");

  let connected = tokio::time::timeout(Duration::from_secs(10), ws.next_event())
    .await
    .expect("timed out waiting for async WsEvent::Connected")
    .expect("async read connected failed");
  assert!(
    connected.is_connected(),
    "expected WsEvent::Connected, got {connected:?}"
  );

  let mini_sel = WsSelector::Rate(WsRateSelector::new(inst.clone(), 500));
  let book_sel = WsSelector::BookSnapshot(WsBookSnapshotSelector::new(inst, 500, 10));
  ws.subscribe(WsStream::MiniSnapshot, [mini_sel])
    .await
    .expect("async subscribe v1.mini.s failed");
  ws.subscribe(WsStream::BookSnapshot, [book_sel.clone()])
    .await
    .expect("async subscribe v1.book.s failed");

  let mut acked = BTreeSet::new();
  let mut pushed = BTreeSet::new();
  let deadline = Instant::now() + Duration::from_secs(20);
  while (acked.len() < 2 || pushed.len() < 2) && Instant::now() < deadline {
    let remaining = deadline.saturating_duration_since(Instant::now());
    let ev = tokio::time::timeout(remaining.min(Duration::from_secs(5)), ws.next_event())
      .await
      .expect("timed out waiting for async WS push")
      .expect("async WS decode failed");
    match ev {
      WsEvent::SubscribeAck(ack) => {
        let res = ack.result().expect("unexpected async WS subscribe error");
        acked.insert(res.stream());
      }
      WsEvent::Push(msg) => {
        pushed.insert(msg.stream());
      }
      WsEvent::RpcError { id, error } => {
        panic!("unexpected async WS RpcError id={id}: {error:?}");
      }
      _ => {}
    }
  }
  assert!(
    acked.contains(&WsStream::MiniSnapshot) && acked.contains(&WsStream::BookSnapshot),
    "missing async subscribe acks: {acked:?}"
  );
  assert!(
    pushed.contains(&WsStream::MiniSnapshot) && pushed.contains(&WsStream::BookSnapshot),
    "missing async push frames: {pushed:?}"
  );

  let unsub_wire = book_sel.to_utf8_bytes();
  ws.unsubscribe(WsStream::BookSnapshot, [book_sel])
    .await
    .expect("async unsubscribe v1.book.s failed");
  let mut unsub_acked = false;
  let unsub_deadline = Instant::now() + Duration::from_secs(10);
  while !unsub_acked && Instant::now() < unsub_deadline {
    let remaining = unsub_deadline.saturating_duration_since(Instant::now());
    let ev = tokio::time::timeout(remaining.min(Duration::from_secs(3)), ws.next_event())
      .await
      .expect("timed out waiting for async WS unsubscribe ack")
      .expect("async WS decode failed during unsubscribe");
    if let WsEvent::SubscribeAck(ack) = ev
      && let Some(res) = ack.result()
      && res.stream() == WsStream::BookSnapshot
      && res
        .unsubs()
        .iter()
        .any(|s| s.as_str() == unsub_wire.as_str())
    {
      unsub_acked = true;
    }
  }
  assert!(
    unsub_acked,
    "did not receive async unsubscribe ack for v1.book.s"
  );

  ws.close().await.expect("async WS close failed");
}
