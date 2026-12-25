//! Offline regression fixtures captured from live GRVT Mainnet and Testnet market-data REST and
//! WebSocket responses, verified under both `serde` and `strict-serde`.

#![cfg(all(feature = "std", feature = "serde"))]

use core::str::FromStr;

use grvtcurl_types::{
  AssetClass, CurrencyId, DayOfWeek, Decimal, FundingType, InstrumentStatus, Kind, MarketSession,
  PaginatedResult, ResultEnvelope, SequenceNumber, SettlementPeriod, ThinVec, TimestampNs,
  WsMethod, WsStream,
  rest::market::{
    Currency, FundingRate, Instrument, Ticker,
    lite::{LiteResultEnvelope, LiteTicker},
  },
  ws::{WsJsonRpcId, WsPushMessage, WsSubscribeAck},
};

#[test]
fn live_currency_wide_ids_mainnet_and_testnet() {
  // Live Mainnet (`id: 256` GHYLD) and Testnet (`id: 65535`) responses exceed `u8::MAX`.
  const PAYLOAD: &str = r#"{
    "result": [
      {"id": 3, "symbol": "USDT", "balance_decimals": 6, "quantity_multiplier": "1000000"},
      {"id": 256, "symbol": "GHYLD", "balance_decimals": 6, "quantity_multiplier": "1000000"},
      {"id": 65535, "symbol": "TESTWIDECURRENCYDONOTDEPLOYTOPROD", "balance_decimals": 6, "quantity_multiplier": "1000000"}
    ]
  }"#;

  let env: ResultEnvelope<ThinVec<Currency>> = serde_json::from_str(PAYLOAD).unwrap();
  let currencies = env.into_result();
  assert_eq!(currencies.len(), 3);
  assert_eq!(currencies[0].id(), CurrencyId::USDT);
  assert_eq!(currencies[1].id(), CurrencyId::new(256));
  assert_eq!(currencies[1].symbol().as_str(), "GHYLD");
  assert_eq!(currencies[2].id(), CurrencyId::new(65_535));
}

#[test]
fn live_spot_swap_and_stable_perp_instruments() {
  // Captured from live Mainnet & Testnet `POST /full/v1/instruments` (`{}`):
  // - `SPOT_SWAP` omits `settlement_period` and `max_position_size`.
  // - `STABLE_PERP` carries `COMMODITY_CME`/`EQUITY_NASDAQ`, risk bands, cap adjustment fields,
  //   and `triple_swap_day`.
  const PAYLOAD: &str = r#"{
    "result": [
      {
        "instrument": "GRVT_USDT_SpotSwap",
        "instrument_hash": "0x039308",
        "base": "GRVT",
        "quote": "USDT",
        "kind": "SPOT_SWAP",
        "venues": ["ORDERBOOK"],
        "base_decimals": 6,
        "quote_decimals": 6,
        "tick_size": "0.0001",
        "min_size": "1.0",
        "create_time": "1796885797980027304",
        "min_notional": "5.0",
        "asset_class": "CRYPTO",
        "status": "ACTIVE"
      },
      {
        "instrument": "BZ_USDC_SFP",
        "instrument_hash": "0x027209",
        "base": "BZ",
        "quote": "USDC",
        "kind": "STABLE_PERP",
        "venues": ["ORDERBOOK", "RFQ"],
        "settlement_period": "PERPETUAL",
        "base_decimals": 9,
        "quote_decimals": 6,
        "tick_size": "0.001",
        "min_size": "1.0",
        "create_time": "1796885797980025174",
        "max_position_size": "980000.0",
        "funding_interval_hours": 24,
        "adjusted_funding_rate_cap": "0.027",
        "adjusted_funding_rate_floor": "-0.027",
        "min_notional": "5.0",
        "asset_class": "COMMODITY_CME",
        "status": "REDUCE_ONLY",
        "guaranteed_exit_band": "0.0",
        "spread_penalty_tolerance": "0.1",
        "funding_cap_adjustment_time": "0",
        "funding_cap_adjustment_value": "0.0",
        "triple_swap_day": "FRIDAY"
      },
      {
        "instrument": "AAPL_USDC_SFP",
        "instrument_hash": "0x027709",
        "base": "AAPL",
        "quote": "USDC",
        "kind": "STABLE_PERP",
        "venues": ["ORDERBOOK", "RFQ"],
        "settlement_period": "PERPETUAL",
        "base_decimals": 9,
        "quote_decimals": 6,
        "tick_size": "0.01",
        "min_size": "0.01",
        "create_time": "1796808850428697524",
        "max_position_size": "15375.0",
        "funding_interval_hours": 24,
        "adjusted_funding_rate_cap": "0.027",
        "adjusted_funding_rate_floor": "-0.027",
        "min_notional": "5.0",
        "asset_class": "EQUITY_NASDAQ",
        "status": "CLOSED",
        "guaranteed_exit_band": "0.0",
        "spread_penalty_tolerance": "0.1",
        "funding_cap_adjustment_time": "0",
        "funding_cap_adjustment_value": "0.0",
        "triple_swap_day": "WEDNESDAY"
      }
    ]
  }"#;

  let env: ResultEnvelope<ThinVec<Instrument>> = serde_json::from_str(PAYLOAD).unwrap();
  let instruments = env.into_result();
  assert_eq!(instruments.len(), 3);

  let spot = &instruments[0];
  assert_eq!(spot.kind(), &Kind::SpotSwap);
  assert_eq!(spot.settlement_period(), None);
  assert_eq!(spot.max_position_size(), None);
  assert_eq!(spot.asset_class(), Some(&AssetClass::Crypto));

  let bz = &instruments[1];
  assert_eq!(bz.kind(), &Kind::StablePerp);
  assert_eq!(bz.settlement_period(), Some(&SettlementPeriod::Perpetual));
  assert_eq!(
    bz.max_position_size(),
    Some(Decimal::from_str("980000.0").unwrap())
  );
  assert_eq!(bz.asset_class(), Some(&AssetClass::CommodityCme));
  assert_eq!(bz.status(), Some(&InstrumentStatus::ReduceOnly));
  assert_eq!(
    bz.guaranteed_exit_band(),
    Some(Decimal::from_str("0.0").unwrap())
  );
  assert_eq!(
    bz.spread_penalty_tolerance(),
    Some(Decimal::from_str("0.1").unwrap())
  );
  assert_eq!(bz.funding_cap_adjustment_time(), Some(TimestampNs::ZERO));
  assert_eq!(
    bz.funding_cap_adjustment_value(),
    Some(Decimal::from_str("0.0").unwrap())
  );
  assert_eq!(bz.triple_swap_day(), Some(DayOfWeek::Friday));

  let aapl = &instruments[2];
  assert_eq!(aapl.asset_class(), Some(&AssetClass::EquityNasdaq));
  assert_eq!(aapl.status(), Some(&InstrumentStatus::Closed));
  assert_eq!(aapl.triple_swap_day(), Some(DayOfWeek::Wednesday));
}

#[test]
fn live_stable_perp_full_and_lite_tickers() {
  const FULL_PAYLOAD: &str = r#"{
    "result": {
      "event_time": "1798137000500000000",
      "instrument": "BZ_USDC_SFP",
      "index_price": "88.209095008",
      "last_price": "94.04",
      "mid_price": "0.0",
      "best_bid_price": "0.0",
      "best_ask_price": "0.0",
      "interest_rate": "0.0",
      "forward_price": "0.0",
      "buy_volume_24h_b": "7.0",
      "sell_volume_24h_b": "13.0",
      "buy_volume_24h_q": "658.199",
      "sell_volume_24h_q": "1211.967",
      "high_price": "94.091",
      "low_price": "91.934",
      "open_price": "92.594",
      "open_interest": "0.0",
      "next_funding_time": "1798236000000000000",
      "status": "REDUCE_ONLY",
      "session": "CLOSE",
      "long_open_interest": "12.5",
      "short_open_interest": "10.0",
      "funding_rate_long_apr_pct": "51.8826095",
      "funding_rate_short_apr_pct": "-61.895043"
    }
  }"#;

  let full: Ticker = serde_json::from_str::<ResultEnvelope<Ticker>>(FULL_PAYLOAD)
    .unwrap()
    .into_result();
  assert_eq!(full.status(), Some(&InstrumentStatus::ReduceOnly));
  assert_eq!(full.session(), Some(&MarketSession::Close));
  assert_eq!(
    full.long_open_interest(),
    Some(Decimal::from_str("12.5").unwrap())
  );
  assert_eq!(
    full.short_open_interest(),
    Some(Decimal::from_str("10.0").unwrap())
  );
  assert_eq!(
    full.funding_rate_long_apr_pct(),
    Some(Decimal::from_str("51.8826095").unwrap())
  );
  assert_eq!(
    full.funding_rate_short_apr_pct(),
    Some(Decimal::from_str("-61.895043").unwrap())
  );

  const LITE_PAYLOAD: &str = r#"{
    "r": {
      "et": "1798137000500000000",
      "i": "BZ_USDC_SFP",
      "ip": "88.209095008",
      "lp": "94.04",
      "mp1": "0.0",
      "bb": "0.0",
      "ba": "0.0",
      "ir": "0.0",
      "fp": "0.0",
      "bv": "7.0",
      "sv": "13.0",
      "bv1": "658.199",
      "sv1": "1211.967",
      "hp": "94.091",
      "lp1": "91.934",
      "op": "92.594",
      "oi": "0.0",
      "nf": "1798236000000000000",
      "s": "REDUCE_ONLY",
      "s1": "CLOSE",
      "lo": "12.5",
      "so": "10.0",
      "fr3": "51.8826095",
      "fr4": "-61.895043"
    }
  }"#;

  let from_lite: Ticker = serde_json::from_str::<LiteResultEnvelope<LiteTicker>>(LITE_PAYLOAD)
    .unwrap()
    .into_result()
    .into_full();
  assert_eq!(from_lite, full);
}

#[test]
fn live_funding_rate_perpetual_and_stable_perp() {
  // Live Mainnet & Testnet `POST /full/v1/funding`:
  // - Standard perpetual rows include `funding_type: "REGULAR"`.
  // - `STABLE_PERP` rows omit `funding_rate` and `funding_rate_8_h_avg` and carry APR fields plus
  //   `funding_multiplier` and `funding_type`.
  const PAYLOAD: &str = r#"{
    "result": [
      {
        "instrument": "BTC_USDT_Perp",
        "funding_rate": "0.01",
        "funding_time": "1798185600000000000",
        "mark_price": "49823.728606513",
        "funding_rate_8_h_avg": "0.01",
        "funding_interval_hours": 8,
        "funding_type": "REGULAR"
      },
      {
        "instrument": "BZ_USDC_SFP",
        "funding_time": "1798137000000000000",
        "mark_price": "88.209095008",
        "funding_interval_hours": 24,
        "funding_rate_long_apr_pct": "51.8826095",
        "funding_rate_short_apr_pct": "-61.895043",
        "funding_multiplier": 3,
        "funding_type": "REGULAR"
      }
    ],
    "next": "eyJmdW5kaW5nVGltZSI6MTc5ODA3MDQwMDAwMDAwMDAwMH0"
  }"#;

  let page: PaginatedResult<ThinVec<FundingRate>> = serde_json::from_str(PAYLOAD).unwrap();
  assert!(page.has_next());
  assert_eq!(page.result().len(), 2);

  let perp = &page.result()[0];
  assert_eq!(
    perp.funding_rate(),
    Some(Decimal::from_str("0.01").unwrap())
  );
  assert_eq!(perp.funding_type(), Some(&FundingType::Regular));
  assert_eq!(perp.funding_multiplier(), None);

  let sfp = &page.result()[1];
  assert_eq!(sfp.funding_rate(), None);
  assert_eq!(sfp.funding_rate_8h_avg(), None);
  assert_eq!(
    sfp.funding_rate_long_apr_pct(),
    Some(Decimal::from_str("51.8826095").unwrap())
  );
  assert_eq!(
    sfp.funding_rate_short_apr_pct(),
    Some(Decimal::from_str("-61.895043").unwrap())
  );
  assert_eq!(sfp.funding_multiplier(), Some(3));
  assert_eq!(sfp.funding_type(), Some(&FundingType::Regular));
}

#[test]
fn live_ws_subscribe_unsubscribe_ack_and_delta_push() {
  const UNSUB_ACK: &str = r#"{
    "jsonrpc": "2.0",
    "result": {
      "stream": "v1.book.d",
      "unsubs": ["BTC_USDT_Perp@500"]
    },
    "id": 99,
    "method": "unsubscribe"
  }"#;

  let ack: WsSubscribeAck = serde_json::from_str(UNSUB_ACK).unwrap();
  assert!(ack.is_ok());
  assert_eq!(ack.id(), WsJsonRpcId::new(99));
  assert_eq!(ack.method(), Some(WsMethod::Unsubscribe));
  let res = ack.result().unwrap();
  assert_eq!(res.stream(), WsStream::BookDelta);
  assert!(res.subs().is_empty());
  assert_eq!(res.unsubs().len(), 1);
  assert_eq!(res.unsubs()[0].as_str(), "BTC_USDT_Perp@500");

  const BOOK_DELTA: &str = r#"{
    "stream": "v1.book.d",
    "selector": "BTC_USDT_Perp@500",
    "sequence_number": "221531",
    "prev_sequence_number": "221530",
    "feed": {
      "event_time": "1798211577000002192",
      "instrument": "BTC_USDT_Perp",
      "bids": [
        {"price": "49257.9", "size": "6.318", "num_orders": 3},
        {"price": "49256.5", "size": "0.0", "num_orders": 0}
      ],
      "asks": []
    }
  }"#;

  let msg: WsPushMessage = serde_json::from_str(BOOK_DELTA).unwrap();
  assert_eq!(msg.stream(), WsStream::BookDelta);
  assert_eq!(msg.selector(), "BTC_USDT_Perp@500");
  assert_eq!(msg.sequence_number(), SequenceNumber::new(221_531));
  assert!(msg.is_contiguous_after(SequenceNumber::new(221_530)));
}
