use core::{mem::size_of, str::FromStr, time::Duration};
use std::string::ToString;

use crate::{
  CurrencyId, Decimal, Empty, Environment, ErrorCode, InvalidBuilderFeeError,
  InvalidEvmAddressError, InvalidHexError, InvalidSignatureRecoveryError, KlineInterval, KlineType,
  Nonce, ParseEnumError, SequenceNumber, SubAccountId, ThinVec, TimeInForce, TimestampMs,
  TimestampNs, TriggerBy, TriggerType, Utf8Bytes, Venue, WsMethod, WsStream,
};

#[test]
fn decimal_exact_precision_arithmetic_and_eip712_floor_scaling() {
  // Live GRVT mainnet extreme: 15 significant digits and scale 9.
  let price = Decimal::from_str_exact("46750.835606339").unwrap();
  assert_eq!(price.to_string(), "46750.835606339");
  assert_eq!(price.scale(), 9);
  assert!(price.is_positive());
  assert!(!price.is_negative());
  assert!(!price.is_zero());

  // Trailing zeros preserved until normalized.
  let exact = Decimal::from_str("68900.5000").unwrap();
  assert_eq!(exact.to_string(), "68900.5000");
  assert_eq!(exact.normalize().to_string(), "68900.5");

  // Official §5.4 EIP-712 precision truncation test vectors (floor, never float).
  let size_trunc = Decimal::from_str_exact("1.1231231239").unwrap();
  let size_clean = Decimal::from_str_exact("1.123123123").unwrap();
  assert_eq!(size_trunc.floor_scaled_u64(9), Some(1_123_123_123));
  assert_eq!(
    size_trunc.floor_scaled_u64(9),
    size_clean.floor_scaled_u64(9)
  );

  let limit_trunc = Decimal::from_str_exact("68900.7771234799").unwrap();
  let limit_clean = Decimal::from_str_exact("68900.777123479").unwrap();
  assert_eq!(limit_trunc.floor_scaled_u64(9), Some(68_900_777_123_479));
  assert_eq!(
    limit_trunc.floor_scaled_u64(9),
    limit_clean.floor_scaled_u64(9)
  );

  // Builder fee centibeep scaling (10^4).
  assert_eq!(
    Decimal::from_str_exact("0.001")
      .unwrap()
      .floor_scaled_u32(4),
    Some(10)
  );
  assert_eq!(
    Decimal::from_str_exact("0.00015")
      .unwrap()
      .floor_scaled_u32(4),
    Some(1)
  );
  // Negative base_decimals scaling (e.g. -3 => 1000 contracts = 1 unit).
  assert_eq!(Decimal::from(1000_u32).floor_scaled_u64(-3), Some(1));
  assert_eq!((-Decimal::ONE).floor_scaled_u64(9), None);

  assert_eq!(
    Decimal::from_scaled_u64(10, 4).unwrap().to_string(),
    "0.0010"
  );
  assert_eq!(
    Decimal::from_scaled_i64(-250, 2).unwrap().to_string(),
    "-2.50"
  );
  assert!(Decimal::from_scaled_u64(1, 29).is_none());

  assert_eq!(
    Decimal::from(2_u32).checked_add(Decimal::from(3_u32)),
    Some(Decimal::from(5_u32))
  );
  assert_eq!(
    Decimal::TEN.checked_sub(Decimal::ONE),
    Some(Decimal::from(9_u32))
  );
  assert_eq!(
    Decimal::TEN.checked_mul(Decimal::TEN),
    Some(Decimal::from(100_u32))
  );
  assert_eq!(Decimal::TEN.checked_div(Decimal::ZERO), None);

  // TryFrom<Utf8Bytes> works unconditionally in core-only builds.
  let from_utf8 = Decimal::try_from(Utf8Bytes::from_static("68900.5")).unwrap();
  assert_eq!(from_utf8.to_string(), "68900.5");
  assert!(Decimal::from_str_exact("not-a-decimal").is_err());
}

#[test]
fn ids_timestamps_and_error_codes() {
  let sub = SubAccountId::from_str("8289849667772468").unwrap();
  assert_eq!(sub.get(), 8_289_849_667_772_468);
  assert!(!sub.is_main());
  assert!(SubAccountId::MAIN.is_main());
  assert_eq!(SubAccountId::MAIN.to_string(), "0");

  let seq0 = SequenceNumber::ZERO;
  assert!(seq0.is_snapshot());
  assert_eq!(seq0.checked_next(), Some(SequenceNumber::new(1)));
  assert_eq!(SequenceNumber::new(u64::MAX).checked_next(), None);

  assert_eq!(Nonce::new(828_700_936).get(), 828_700_936);
  assert_eq!(CurrencyId::USDT.get(), 3);

  let ns = TimestampNs::from_str("1797008271045564077").unwrap();
  assert!(!ns.is_zero());
  assert_eq!(ns.as_nanos(), 1_797_008_271_045_564_077);
  assert_eq!(ns.as_millis_trunc(), TimestampMs::new(1_797_008_271_045));
  assert_eq!(ns.as_secs_trunc(), 1_797_008_271);
  assert_eq!(
    ns.checked_add_nanos(1_000_000),
    Some(TimestampNs::new(1_797_008_271_046_564_077))
  );
  assert_eq!(
    ns.checked_sub_nanos(1_000_000),
    Some(TimestampNs::new(1_797_008_271_044_564_077))
  );
  assert!(TimestampNs::ZERO.is_zero());

  let ms = TimestampMs::new(1_797_008_271_045);
  assert_eq!(
    ms.to_nanos(),
    Some(TimestampNs::new(1_797_008_271_045_000_000))
  );
  assert_eq!(TimestampMs::new(i64::MAX).to_nanos(), None);

  assert!(ErrorCode::RATE_LIMITED.is_rate_limit());
  assert!(ErrorCode::HTTP_RATE_LIMITED.is_rate_limit());
  assert!(!ErrorCode::INVALID_REQUEST.is_rate_limit());
  assert!(ErrorCode::UNAUTHENTICATED.is_auth_error());
  assert!(ErrorCode::UNAUTHORIZED.is_auth_error());
  assert!(ErrorCode::IP_NOT_WHITELISTED.is_auth_error());
  assert_eq!(ErrorCode::UNAUTHENTICATED.get(), 1000);
  assert_eq!(ErrorCode::INVALID_REQUEST.get(), 1003);

  assert_eq!(InvalidEvmAddressError::new(), InvalidEvmAddressError);
  assert_eq!(InvalidHexError::new(), InvalidHexError);
  assert_eq!(Empty, Empty);
  assert_eq!(ParseEnumError::new("Venue").expected(), "Venue");
  assert_eq!(
    InvalidBuilderFeeError::new(-Decimal::ONE).fee(),
    -Decimal::ONE
  );
  assert_eq!(InvalidSignatureRecoveryError::new(29).v(), 29);

  // Native packvec::ThinVec null-pointer niche layout.
  assert_eq!(size_of::<ThinVec<u64>>(), size_of::<usize>());
  assert_eq!(size_of::<Option<ThinVec<u64>>>(), size_of::<usize>());
  let empty: ThinVec<u64> = ThinVec::empty();
  assert!(empty.is_empty());
  assert_eq!(empty.len(), 0);
}

#[test]
fn closed_enums_hosts_chain_ids_and_intervals() {
  assert_eq!(Environment::Mainnet.chain_id(), 325);
  assert_eq!(Environment::Testnet.chain_id(), 326);
  assert_eq!(Environment::Staging.chain_id(), 327);
  assert_eq!(Environment::Dev.chain_id(), 327);
  assert_eq!(Environment::Mainnet.edge_host(), "https://edge.grvt.io");
  assert_eq!(
    Environment::Mainnet.market_data_host(),
    "https://market-data.grvt.io"
  );
  assert_eq!(Environment::Mainnet.trades_host(), "https://trades.grvt.io");
  assert_eq!(
    Environment::Testnet.market_data_ws_url(),
    "wss://market-data.testnet.grvt.io/ws/full"
  );
  assert_eq!(
    Environment::Mainnet.trades_lite_ws_url(),
    "wss://trades.grvt.io/ws/lite"
  );
  assert_eq!(
    Environment::try_from(Utf8Bytes::from_static("PROD")).unwrap(),
    Environment::Mainnet
  );

  assert_eq!(Venue::from_str("ORDERBOOK").unwrap(), Venue::Orderbook);
  assert_eq!(Venue::from_str("RFQ").unwrap(), Venue::Rfq);
  assert!(Venue::from_str("UNKNOWN").is_err());

  let tifs = [
    ("GOOD_TILL_TIME", TimeInForce::GoodTillTime, 1),
    ("ALL_OR_NONE", TimeInForce::AllOrNone, 2),
    ("IMMEDIATE_OR_CANCEL", TimeInForce::ImmediateOrCancel, 3),
    ("FILL_OR_KILL", TimeInForce::FillOrKill, 4),
    (
      "RETAIL_PRICE_IMPROVEMENT",
      TimeInForce::RetailPriceImprovement,
      5,
    ),
  ];
  for (wire, variant, code) in tifs {
    assert_eq!(TimeInForce::from_str(wire).unwrap(), variant);
    assert_eq!(variant.as_str(), wire);
    assert_eq!(variant.eip712_code(), code);
    assert_eq!(TimeInForce::from_eip712_code(code), Some(variant));
  }
  assert_eq!(TimeInForce::from_eip712_code(0), None);
  assert_eq!(TimeInForce::from_eip712_code(6), None);

  let intervals = [
    ("CI_1_M", KlineInterval::Ci1m, 60),
    ("CI_3_M", KlineInterval::Ci3m, 180),
    ("CI_5_M", KlineInterval::Ci5m, 300),
    ("CI_15_M", KlineInterval::Ci15m, 900),
    ("CI_30_M", KlineInterval::Ci30m, 1800),
    ("CI_1_H", KlineInterval::Ci1h, 3600),
    ("CI_2_H", KlineInterval::Ci2h, 7200),
    ("CI_4_H", KlineInterval::Ci4h, 14_400),
    ("CI_6_H", KlineInterval::Ci6h, 21_600),
    ("CI_8_H", KlineInterval::Ci8h, 28_800),
    ("CI_12_H", KlineInterval::Ci12h, 43_200),
    ("CI_1_D", KlineInterval::Ci1d, 86_400),
    ("CI_3_D", KlineInterval::Ci3d, 3 * 86_400),
    ("CI_5_D", KlineInterval::Ci5d, 5 * 86_400),
    ("CI_1_W", KlineInterval::Ci1w, 7 * 86_400),
    ("CI_2_W", KlineInterval::Ci2w, 14 * 86_400),
    ("CI_3_W", KlineInterval::Ci3w, 21 * 86_400),
    ("CI_4_W", KlineInterval::Ci4w, 28 * 86_400),
  ];
  for (wire, variant, secs) in intervals {
    assert_eq!(KlineInterval::from_str(wire).unwrap(), variant);
    assert_eq!(variant.as_str(), wire);
    assert_eq!(variant.as_duration(), Duration::from_secs(secs));
  }

  assert_eq!(KlineType::from_str("TRADE").unwrap(), KlineType::Trade);
  assert_eq!(KlineType::from_str("MARK").unwrap(), KlineType::Mark);
  assert_eq!(KlineType::from_str("INDEX").unwrap(), KlineType::Index);
  assert_eq!(KlineType::from_str("MID").unwrap(), KlineType::Mid);

  assert_eq!(
    TriggerType::from_str("TAKE_PROFIT").unwrap(),
    TriggerType::TakeProfit
  );
  assert_eq!(TriggerBy::from_str("LAST").unwrap(), TriggerBy::Last);
  assert_eq!(
    WsMethod::from_str("v1/create_order").unwrap(),
    WsMethod::CreateOrder
  );

  assert!(WsStream::MiniSnapshot.is_public());
  assert!(WsStream::MiniSnapshot.is_snapshot_stream());
  assert!(!WsStream::MiniDelta.is_snapshot_stream());
  assert!(WsStream::Order.is_private());
  assert!(WsStream::Withdrawal.is_private());
  assert_eq!(
    WsStream::from_str("v1.state").unwrap(),
    WsStream::OrderState
  );
  assert_eq!(WsStream::from_str("v1.cancel").unwrap(), WsStream::Cancel);
}

#[cfg(feature = "serde")]
mod serde_core_tests {
  use super::*;

  #[test]
  fn decimal_and_stringified_int_wire_fidelity() {
    let dec: Decimal = serde_json::from_str(r#""46750.835606339""#).unwrap();
    assert_eq!(serde_json::to_string(&dec).unwrap(), r#""46750.835606339""#);
    assert!(serde_json::from_str::<Decimal>("46750.835").is_err());

    // Nanosecond timestamp must serialize/deserialize as a quoted JSON string.
    let ts: TimestampNs = serde_json::from_str(r#""1797008271045564077""#).unwrap();
    assert_eq!(ts.as_nanos(), 1_797_008_271_045_564_077);
    assert_eq!(
      serde_json::to_string(&ts).unwrap(),
      r#""1797008271045564077""#
    );
    assert!(serde_json::from_str::<TimestampNs>("1797008271045564077").is_err());

    // SubAccountId and SequenceNumber serialize/deserialize as quoted JSON strings.
    let sub: SubAccountId = serde_json::from_str(r#""8289849667772468""#).unwrap();
    assert_eq!(sub.get(), 8_289_849_667_772_468);
    assert_eq!(
      serde_json::to_string(&sub).unwrap(),
      r#""8289849667772468""#
    );
    assert!(serde_json::from_str::<SubAccountId>("8289849667772468").is_err());

    let seq: SequenceNumber = serde_json::from_str(r#""260051""#).unwrap();
    assert_eq!(seq.get(), 260_051);
    assert_eq!(serde_json::to_string(&seq).unwrap(), r#""260051""#);
    assert!(serde_json::from_str::<SequenceNumber>("260051").is_err());

    // Empty accepts null and {} and respects strict-serde.
    assert_eq!(serde_json::from_str::<Empty>("null").unwrap(), Empty);
    assert_eq!(serde_json::from_str::<Empty>("{}").unwrap(), Empty);
    assert_eq!(serde_json::to_string(&Empty).unwrap(), "{}");
    let extra = serde_json::from_str::<Empty>(r#"{"extra":1}"#);
    #[cfg(feature = "strict-serde")]
    assert!(extra.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(extra.unwrap(), Empty);
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use std::format;

  use super::*;
  use crate::{
    AccountId, AssetClass, ClientOrderId, EvmAddress, HexBytes32, InstrumentHash, InstrumentName,
    Kind, MarketSession, NonZeroAddress, OrderRejectReason, TransferType, VaultId,
    rest::{
      auth::{ApiKeyLoginRequest, SessionCredentials},
      trading::{
        BuilderFeeSpec, Order, OrderLeg, OrderMetadata, Signature, VaultRedeemCancelRequest,
        VaultRequest,
      },
    },
    ws::{
      WsBookSnapshotSelector, WsCandleSelector, WsRateSelector, WsSelector, WsSubAccountSelector,
      WsTradeSelector,
    },
  };

  #[test]
  fn hex_address_validation_builder_spec_and_redaction() {
    let builder = NonZeroAddress::try_new("0xAbC1230001230001230001230001230001230001").unwrap();
    assert_eq!(
      builder.as_str(),
      "0xAbC1230001230001230001230001230001230001"
    );
    assert!(NonZeroAddress::try_new(EvmAddress::ZERO_STR).is_err());
    assert!(NonZeroAddress::try_new("").is_err());
    assert!(NonZeroAddress::try_new("0").is_err());
    assert!(NonZeroAddress::try_new("0x1234").is_err());

    assert!(EvmAddress::from("").is_zero_or_empty());
    assert!(EvmAddress::from("0").is_zero_or_empty());
    assert!(EvmAddress::from(EvmAddress::ZERO_STR).is_zero_or_empty());
    assert!(!builder.as_address().is_zero_or_empty());

    let hash = InstrumentHash::try_new("0x030501").unwrap();
    assert!(hash.is_valid());
    assert!(InstrumentHash::try_new("0x").is_err());
    assert!(InstrumentHash::try_new("030501").is_err());

    let r =
      HexBytes32::try_new("0xb00512d986a718b15136a8ba23de1c1ec84bbdb9958629cbbe4909bae620bb04")
        .unwrap();
    assert!(r.is_valid());
    assert!(HexBytes32::try_new("0x1234").is_err());

    let spec =
      BuilderFeeSpec::try_new(builder.clone(), Decimal::from_str("0.001").unwrap()).unwrap();
    assert_eq!(spec.fee_centibeeps(), Some(10));
    assert!(BuilderFeeSpec::try_new(builder.clone(), -Decimal::ONE).is_err());

    // Build Order with BuilderFeeSpec vs sentinel builder.
    let sig = Signature::new(
      EvmAddress::from("0xc73c0c2538fd9b833d20933ccc88fdaa74fcb0d0"),
      r.clone(),
      HexBytes32::try_new("0x79f706de61c68cc14d7734594b5d8689df2b2a7b25951f9a3f61d799f4327ffc")
        .unwrap(),
      28,
      TimestampNs::new(1_730_800_479_321_350_000),
      Nonce::new(828_700_936),
    );
    assert!(sig.validate_recovery_id().is_ok());

    let leg = OrderLeg::new(
      InstrumentName::from_static("BTC_USDT_Perp"),
      Decimal::from_str("1.013").unwrap(),
      Decimal::from_str("68900.5").unwrap(),
      false,
    );
    #[cfg(target_has_atomic = "ptr")]
    let legs = ThinVec::from_slice(&[leg]);
    #[cfg(not(target_has_atomic = "ptr"))]
    let legs = {
      let _ = leg;
      ThinVec::empty()
    };
    let plain_order = Order::new(
      SubAccountId::new(8_289_849_667_772_468),
      TimeInForce::GoodTillTime,
      legs,
      sig,
      OrderMetadata::new(ClientOrderId::from_static("23042")),
    );
    assert!(!plain_order.has_builder());
    assert_eq!(plain_order.builder_fee_spec(), None);

    let zero_builder = plain_order
      .clone()
      .with_builder(EvmAddress::from_static(EvmAddress::ZERO_STR))
      .with_builder_fee(Decimal::ZERO);
    assert!(!zero_builder.has_builder());
    assert_eq!(zero_builder.builder_fee_spec(), None);

    let with_builder = plain_order.with_builder_fee_spec(spec.clone());
    assert!(with_builder.has_builder());
    assert_eq!(with_builder.builder_fee_spec(), Some(spec));

    // Secret redaction in Debug output.
    let login = ApiKeyLoginRequest::new("super-secret-api-key");
    let login_dbg = format!("{login:?}");
    assert!(!login_dbg.contains("super-secret-api-key"));
    assert!(login_dbg.contains("[REDACTED]"));

    let creds = SessionCredentials::new(
      "secret-gravity-cookie",
      AccountId::from_static("acc-1"),
      TimestampMs::new(2_000_000),
    );
    let creds_dbg = format!("{creds:?}");
    assert!(!creds_dbg.contains("secret-gravity-cookie"));
    assert!(creds_dbg.contains("[REDACTED]"));
    assert!(!creds.is_expired(TimestampMs::new(1_900_000)));
    assert!(creds.needs_refresh(TimestampMs::new(1_950_000), 60_000));
    assert!(!creds.needs_refresh(TimestampMs::new(1_900_000), 60_000));

    let vault_cancel = VaultRequest::RedeemCancel(VaultRedeemCancelRequest::new(
      AccountId::from_static("acc-1"),
      VaultId::from_static("vault-7"),
    ));
    assert_eq!(vault_cancel.endpoint_path(), "/full/v1/vault_redeem_cancel");
  }

  #[test]
  fn open_enums_and_ws_selectors() {
    assert!(Kind::from("PERPETUAL").is_perpetual());
    assert!(Kind::from("STABLE_PERP").is_stable_perp());
    assert_eq!(
      Kind::from("FUTURE_EXOTIC").unwrap_other().as_str(),
      "FUTURE_EXOTIC"
    );

    assert!(AssetClass::from("CRYPTO").is_crypto());
    assert!(AssetClass::from("COMMODITY").is_commodity());
    assert!(AssetClass::from("EQUITY").is_equity());
    assert!(MarketSession::from("REGULAR").is_regular());
    assert!(OrderRejectReason::from("FAIL_POST_ONLY").is_fail_post_only());
    assert!(TransferType::from("STANDARD").is_standard());

    let rate = WsSelector::Rate(WsRateSelector::new(
      InstrumentName::from_static("BTC_USDT_Perp"),
      500,
    ));
    assert_eq!(rate.to_utf8_bytes().as_str(), "BTC_USDT_Perp@500");

    let book = WsSelector::BookSnapshot(WsBookSnapshotSelector::new(
      InstrumentName::from_static("BTC_USDT_Perp"),
      500,
      10,
    ));
    assert_eq!(book.to_utf8_bytes().as_str(), "BTC_USDT_Perp@500-10");

    let trade = WsSelector::Trade(WsTradeSelector::new(
      InstrumentName::from_static("BTC_USDT_Perp"),
      50,
    ));
    assert_eq!(trade.to_utf8_bytes().as_str(), "BTC_USDT_Perp@50");

    let candle = WsSelector::Candle(WsCandleSelector::new(
      InstrumentName::from_static("BTC_USDT_Perp"),
      KlineInterval::Ci1m,
      KlineType::Trade,
    ));
    assert_eq!(
      candle.to_utf8_bytes().as_str(),
      "BTC_USDT_Perp@CI_1_M-TRADE"
    );

    let sub_all = WsSelector::SubAccount(WsSubAccountSelector::new(SubAccountId::new(
      8_289_849_667_772_468,
    )));
    assert_eq!(sub_all.to_utf8_bytes().as_str(), "8289849667772468");

    let sub_inst = WsSelector::SubAccount(
      WsSubAccountSelector::new(SubAccountId::new(8_289_849_667_772_468))
        .with_instrument(InstrumentName::from_static("BTC_USDT_Perp")),
    );
    assert_eq!(
      sub_inst.to_utf8_bytes().as_str(),
      "8289849667772468-BTC_USDT_Perp"
    );

    assert_eq!(WsSelector::MainAccount.to_utf8_bytes().as_str(), "");
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_alloc_tests {
  use super::*;
  use crate::{
    AccountId, ApiError, AssetClass, ClientOrderId, CurrencySymbol, DepositStatus, EvmAddress,
    HexBytes32, InstrumentName, InstrumentStatus, Kind, MarginType, MarketSession, NonZeroAddress,
    OrderId, OrderRejectReason, OrderStatus, PaginatedResult, ResultEnvelope, SettlementPeriod,
    TransferType, WithdrawalStatus,
    rest::{
      auth::{ApiKeyLoginRequest, WalletLoginRequest},
      market::{
        AllInstrumentsRequest, Currency, FundingRate, Instrument, Kline, KlineRequest, MiniTicker,
        PublicTrade, Ticker,
        lite::{LiteMiniTicker, LiteOrderBook, LiteResultEnvelope, LiteTicker},
      },
      trading::{
        AckResponse, AggregatedAccountSummary, BuilderFeeSpec, CancelAllOrdersRequest,
        CancelOnDisconnectRequest, CancelOrderRequest, CreateOrderRequest, DepositRecord, Fill,
        FundingAccountSummary, FundingPayment, InitialLeverageResult, Order, Position,
        SetDeriskMmRatioRequest, SetInitialLeverageRequest, Signature, SubAccountSummary,
        TransferRecord, TransferRequest, VaultInvestRequest, VaultInvestorSummary,
        VaultManagerInvestorHistoryItem, VaultRedemptionQueueItem, WithdrawalRecord,
        WithdrawalRequest,
      },
    },
    ws::{
      WsJsonRpcId, WsJsonRpcRequest, WsJsonRpcResponse, WsPushEnvelope, WsPushMessage,
      WsSubscribeAck,
    },
  };
  #[cfg(target_has_atomic = "ptr")]
  use crate::{
    rest::market::OrderBook,
    ws::{WsSelector, WsSubscribeParams},
  };

  #[test]
  fn api_error_and_market_data_full_and_lite_fixtures() {
    // Live-verified 401 error from §2.
    let err: ApiError = serde_json::from_str(
      r#"{"code":1000,"message":"You need to authenticate prior to using this functionality","status":401}"#,
    )
    .unwrap();
    assert_eq!(err.code(), ErrorCode::UNAUTHENTICATED);
    assert_eq!(err.status(), 401);
    assert_eq!(
      err.message(),
      "You need to authenticate prior to using this functionality"
    );

    // Currency accepts both integer and string quantity_multiplier.
    let currencies: ResultEnvelope<ThinVec<Currency>> = serde_json::from_str(
      r#"{"result":[
        {"id":3,"symbol":"USDT","balance_decimals":6,"quantity_multiplier":1000000},
        {"id":1,"symbol":"BTC","balance_decimals":8,"quantity_multiplier":"100000000"}
      ]}"#,
    )
    .unwrap();
    assert_eq!(currencies.result().len(), 2);
    assert_eq!(currencies.result()[0].id(), CurrencyId::USDT);
    assert_eq!(currencies.result()[0].quantity_multiplier(), 1_000_000);
    assert_eq!(currencies.result()[1].quantity_multiplier(), 100_000_000);

    // Instrument across crypto and RWA equity with negative base_decimals.
    let all_req = AllInstrumentsRequest::new().with_is_active(true);
    assert_eq!(
      serde_json::to_string(&all_req).unwrap(),
      r#"{"is_active":true}"#
    );

    let insts: ResultEnvelope<ThinVec<Instrument>> = serde_json::from_str(
      r#"{"result":[
        {
          "instrument":"BTC_USDT_Perp",
          "instrument_hash":"0x030501",
          "base":"BTC",
          "quote":"USDT",
          "kind":"PERPETUAL",
          "venues":["ORDERBOOK","RFQ"],
          "settlement_period":"PERPETUAL",
          "base_decimals":9,
          "quote_decimals":6,
          "tick_size":"0.1",
          "min_size":"0.001",
          "create_time":"1700000000000000000",
          "max_position_size":"500",
          "funding_interval_hours":8,
          "adjusted_funding_rate_cap":"0.0075",
          "adjusted_funding_rate_floor":"-0.0075",
          "min_notional":"5",
          "asset_class":"CRYPTO",
          "status":"ACTIVE",
          "session":"CONTINUOUS"
        },
        {
          "instrument":"NVDA_USDT_Perp",
          "instrument_hash":"0x050201",
          "base":"NVDA",
          "quote":"USDT",
          "kind":"PERPETUAL",
          "venues":["ORDERBOOK"],
          "settlement_period":"PERPETUAL",
          "base_decimals":-3,
          "quote_decimals":6,
          "tick_size":"0.01",
          "min_size":"1",
          "create_time":"1730000000000000000",
          "max_position_size":"100000",
          "min_notional":"10",
          "asset_class":"EQUITY",
          "status":"ACTIVE",
          "session":"REGULAR"
        }
      ]}"#,
    )
    .unwrap();
    assert_eq!(insts.result().len(), 2);
    assert_eq!(insts.result()[0].venues(), &[Venue::Orderbook, Venue::Rfq]);
    assert_eq!(insts.result()[0].kind(), &Kind::Perpetual);
    assert_eq!(
      insts.result()[0].settlement_period(),
      &SettlementPeriod::Perpetual
    );
    assert_eq!(insts.result()[1].base_decimals(), -3);
    assert_eq!(insts.result()[1].asset_class(), Some(&AssetClass::Equity));
    assert_eq!(insts.result()[1].status(), Some(&InstrumentStatus::Active));

    // Full 28-field Ticker.
    let ticker_env: ResultEnvelope<Ticker> = serde_json::from_str(
      r#"{"result":{
        "event_time":"1797008271045564077",
        "instrument":"BTC_USDT_Perp",
        "mark_price":"92400.5",
        "index_price":"92395.2",
        "last_price":"92401.0",
        "last_size":"0.25",
        "mid_price":"92400.5",
        "best_bid_price":"92400.0",
        "best_bid_size":"4.5",
        "best_ask_price":"92401.0",
        "best_ask_size":"3.2",
        "funding_rate_8h_curr":"0.0001",
        "funding_rate_8h_avg":"0.000095",
        "interest_rate":"0.0001",
        "forward_price":"92405.0",
        "buy_volume_24h_b":"1200.5",
        "sell_volume_24h_b":"1180.2",
        "buy_volume_24h_q":"110926200.0",
        "sell_volume_24h_q":"109050480.0",
        "high_price":"93500.0",
        "low_price":"91200.0",
        "open_price":"91800.0",
        "open_interest":"15234.5",
        "long_short_ratio":"1.12",
        "funding_rate":"0.0001",
        "funding_interval_hours":8,
        "next_funding_time":"1797024000000000000",
        "status":"ACTIVE",
        "session":"REGULAR"
      }}"#,
    )
    .unwrap();
    let ticker = ticker_env.into_result();
    assert_eq!(ticker.session(), Some(&MarketSession::Regular));
    assert_eq!(
      ticker.funding_rate_8h_avg(),
      Some(Decimal::from_str("0.000095").unwrap())
    );
    assert_eq!(
      ticker.next_funding_time(),
      Some(TimestampNs::new(1_797_024_000_000_000_000))
    );

    // Lite mini, ticker, and orderbook conversion into canonical full types.
    let lite_mini: LiteResultEnvelope<LiteMiniTicker> = serde_json::from_str(
      r#"{"r":{"et":"1797008271045564077","i":"BTC_USDT_Perp","bb":"92400.0","bb1":"4.5","ba":"92401.0","ba1":"3.2","mp":"92400.5"}}"#,
    )
    .unwrap();
    let full_mini: MiniTicker = lite_mini.into_result().into_full();
    assert_eq!(
      full_mini.best_bid_price(),
      Some(Decimal::from_str("92400.0").unwrap())
    );

    let lite_ticker: LiteTicker = serde_json::from_str(
      r#"{"et":"1797008271045564077","i":"BTC_USDT_Perp","bb":"92400.0","fr":"0.0001","fr1":"0.000095","oi":"15234.5","ls1":"1.12","s":"ACTIVE","s1":"REGULAR"}"#,
    )
    .unwrap();
    let converted_ticker: Ticker = lite_ticker.into_full();
    assert_eq!(converted_ticker.session(), Some(&MarketSession::Regular));
    assert_eq!(
      converted_ticker.long_short_ratio(),
      Some(Decimal::from_str("1.12").unwrap())
    );

    let lite_book: LiteOrderBook = serde_json::from_str(
      r#"{"et":"1797008271045564077","i":"BTC_USDT_Perp","b":[{"p":"92400.0","s":"2.5","no":3}],"a":[{"p":"92401.0","s":"1.5","no":2}]}"#,
    )
    .unwrap();
    assert_eq!(lite_book.bids().len(), 1);
    #[cfg(target_has_atomic = "ptr")]
    {
      let full_book: OrderBook = lite_book.into_full();
      assert_eq!(full_book.bids().len(), 1);
      assert_eq!(full_book.bids()[0].num_orders(), 3);
      assert_eq!(
        full_book.asks()[0].price(),
        Decimal::from_str("92401.0").unwrap()
      );
    }

    // PublicTrade with hyphenated trade_id and is_rpi.
    let trade: PublicTrade = serde_json::from_str(
      r#"{"event_time":"1797008271045564077","instrument":"BTC_USDT_Perp","is_taker_buyer":true,"size":"0.15","price":"92401.0","trade_id":"236249667-1","venue":"ORDERBOOK","is_rpi":true}"#,
    )
    .unwrap();
    assert_eq!(trade.trade_id().as_str(), "236249667-1");
    assert!(trade.is_rpi());
    assert_eq!(trade.venue(), Venue::Orderbook);

    // Paginated Kline + Base64url cursor & KlineRequest "type" rename.
    let kline_req = KlineRequest::new(
      InstrumentName::from_static("BTC_USDT_Perp"),
      KlineInterval::Ci1m,
      KlineType::Trade,
    )
    .with_limit(100);
    let kline_req_json = serde_json::to_string(&kline_req).unwrap();
    assert!(kline_req_json.contains(r#""type":"TRADE""#));
    assert!(kline_req_json.contains(r#""interval":"CI_1_M""#));

    let klines: PaginatedResult<ThinVec<Kline>> = serde_json::from_str(
      r#"{"result":[{"open_time":"1797001200000000000","close_time":"1797001260000000000","open":"92000.0","close":"92100.0","high":"92150.0","low":"91950.0","volume_b":"12.5","volume_q":"1150625.0","trades":42,"instrument":"BTC_USDT_Perp"}],"next":"eyJvcGVuVGltZSI6MTc5NzAwMTIwMDAwMDAwMDAwMH0"}"#,
    )
    .unwrap();
    assert!(klines.has_next());
    assert_eq!(
      klines.next_cursor().unwrap().as_str(),
      "eyJvcGVuVGltZSI6MTc5NzAwMTIwMDAwMDAwMDAwMH0"
    );

    // Quirk #2: FundingRate wire field is `funding_rate_8_h_avg` (underscore between 8 and h).
    let funding_page: PaginatedResult<ThinVec<FundingRate>> = serde_json::from_str(
      r#"{"result":[{"instrument":"BTC_USDT_Perp","funding_rate":"0.0001","funding_time":"1797004800000000000","mark_price":"92400.0","funding_rate_8_h_avg":"0.000095","funding_interval_hours":8}],"next":""}"#,
    )
    .unwrap();
    assert!(!funding_page.has_next());
    assert_eq!(
      funding_page.result()[0].funding_rate_8h_avg(),
      Some(Decimal::from_str("0.000095").unwrap())
    );
    let funding_ser = serde_json::to_string(&funding_page.result()[0]).unwrap();
    assert!(funding_ser.contains(r#""funding_rate_8_h_avg":"0.000095""#));
  }

  #[test]
  fn auth_orders_accounts_transfers_and_vaults_round_trip() {
    let api_login = ApiKeyLoginRequest::new("api-key-test");
    assert_eq!(
      serde_json::to_string(&api_login).unwrap(),
      r#"{"api_key":"api-key-test"}"#
    );

    let sig = Signature::new(
      EvmAddress::from_static("0xc73c0c2538fd9b833d20933ccc88fdaa74fcb0d0"),
      HexBytes32::try_new("0x604ecc3c80d8498e83fb28a77e950c370fb28af20b2f8766403f6d09facb7d2a")
        .unwrap(),
      HexBytes32::try_new("0x79f706de61c68cc14d7734594b5d8689df2b2a7b25951f9a3f61d799f4327ffc")
        .unwrap(),
      28,
      TimestampNs::new(1_730_800_479_321_350_000),
      Nonce::new(828_700_936),
    )
    .with_chain_id(326);
    let wallet_login = WalletLoginRequest::new(
      EvmAddress::from_static("0xc73c0c2538fd9b833d20933ccc88fdaa74fcb0d0"),
      sig.clone(),
    );
    let wl_rt: WalletLoginRequest =
      serde_json::from_str(&serde_json::to_string(&wallet_login).unwrap()).unwrap();
    assert_eq!(wl_rt, wallet_login);

    // OrderWithBuilderFee + TP/SL trigger + OrderState.
    let order_json = r#"{
      "order_id": "0x0101010503a100000000000000000001",
      "sub_account_id": "8289849667772468",
      "is_market": false,
      "time_in_force": "GOOD_TILL_TIME",
      "post_only": true,
      "reduce_only": false,
      "legs": [{
        "instrument": "BTC_USDT_Perp",
        "size": "1.013",
        "limit_price": "68900.5",
        "is_buying_asset": false
      }],
      "signature": {
        "signer": "0xc73c0c2538fd9b833d20933ccc88fdaa74fcb0d0",
        "r": "0x604ecc3c80d8498e83fb28a77e950c370fb28af20b2f8766403f6d09facb7d2a",
        "s": "0x79f706de61c68cc14d7734594b5d8689df2b2a7b25951f9a3f61d799f4327ffc",
        "v": 28,
        "expiration": "1730800479321350000",
        "nonce": 828700936,
        "chain_id": "326"
      },
      "metadata": {
        "client_order_id": "23042",
        "create_time": "1730800470000000000",
        "trigger": {
          "trigger_type": "TAKE_PROFIT",
          "tpsl": {
            "trigger_by": "LAST",
            "trigger_price": "70000.0",
            "close_position": false,
            "is_split_position": false
          }
        }
      },
      "state": {
        "status": "OPEN",
        "reject_reason": "UNSPECIFIED",
        "book_size": ["1.013"],
        "traded_size": ["0.0"],
        "update_time": "1730800470100000000",
        "avg_fill_price": ["0.0"]
      },
      "builder": "0xAbC1230001230001230001230001230001230001",
      "builder_fee": "0.001"
    }"#;
    let order: Order = serde_json::from_str(order_json).unwrap();
    assert_eq!(order.signature().chain_id(), Some(326));
    assert_eq!(order.state().unwrap().status(), &OrderStatus::Open);
    assert_eq!(
      order.state().unwrap().reject_reason(),
      Some(&OrderRejectReason::Unspecified)
    );
    let bspec = order.builder_fee_spec().unwrap();
    assert_eq!(bspec.fee_centibeeps(), Some(10));
    assert_eq!(
      bspec.builder().as_str(),
      "0xAbC1230001230001230001230001230001230001"
    );

    let create_req = CreateOrderRequest::new(order.clone());
    let create_rt: CreateOrderRequest =
      serde_json::from_str(&serde_json::to_string(&create_req).unwrap()).unwrap();
    assert_eq!(create_rt, create_req);

    // Cancel & CancelOnDisconnect (string + int countdown_time).
    let cancel_req = CancelOrderRequest::new(SubAccountId::new(8_289_849_667_772_468))
      .with_client_order_id(ClientOrderId::from_static("23042"))
      .with_time_to_live_ms(2000);
    let cancel_rt: CancelOrderRequest =
      serde_json::from_str(&serde_json::to_string(&cancel_req).unwrap()).unwrap();
    assert_eq!(cancel_rt, cancel_req);

    let cod_int: CancelOnDisconnectRequest =
      serde_json::from_str(r#"{"sub_account_id":"8289849667772468","countdown_time":30000}"#)
        .unwrap();
    let cod_str: CancelOnDisconnectRequest =
      serde_json::from_str(r#"{"sub_account_id":"8289849667772468","countdown_time":"30000"}"#)
        .unwrap();
    assert_eq!(cod_int, cod_str);
    assert_eq!(cod_int.countdown_time(), Some(TimestampMs::new(30_000)));
    assert!(
      serde_json::from_str::<AckResponse>(r#"{"ack":true}"#)
        .unwrap()
        .ack()
    );

    // Position, Fill, FundingPayment, SubAccountSummary, Funding/Aggregated summaries, Leverage.
    let pos: Position = serde_json::from_str(
      r#"{"event_time":"1797008271045564077","sub_account_id":"8289849667772468","instrument":"BTC_USDT_Perp","size":"0.5","notional":"46200.0","entry_price":"91000.0","mark_price":"92400.0","unrealized_pnl":"700.0","realized_pnl":"-12.5","est_liquidation_price":"82000.0","leverage":"10"}"#,
    )
    .unwrap();
    assert_eq!(pos.unrealized_pnl(), Decimal::from_str("700.0").unwrap());

    let fill: Fill = serde_json::from_str(
      r#"{"event_time":"1797008271045564077","sub_account_id":"8289849667772468","instrument":"BTC_USDT_Perp","is_buyer":true,"is_taker":false,"size":"0.5","price":"91000.0","fee":"-4.55","fee_rate":"-0.0001","trade_id":"236249667-1","order_id":"0x01","venue":"ORDERBOOK","is_rpi":false,"builder":"0xAbC1230001230001230001230001230001230001","builder_fee_rate":"0.001","builder_fee":"45.5"}"#,
    )
    .unwrap();
    assert_eq!(fill.builder_fee(), Some(Decimal::from_str("45.5").unwrap()));

    let fp: FundingPayment = serde_json::from_str(
      r#"{"event_time":"1797004800000000000","sub_account_id":"8289849667772468","instrument":"BTC_USDT_Perp","currency":"USDT","amount":"-4.62","tx_id":"fp-1"}"#,
    )
    .unwrap();
    assert_eq!(fp.tx_id(), Some("fp-1"));

    let sub_summary: SubAccountSummary = serde_json::from_str(
      r#"{"event_time":"1797008271045564077","sub_account_id":"8289849667772468","margin_type":"SIMPLE_CROSS_MARGIN","settle_currency":"USDT","unrealized_pnl":"700.0","total_equity":"15700.0","initial_margin":"4620.0","maintenance_margin":"2310.0","available_balance":"11080.0","spot_balances":[{"currency":"USDT","balance":"15000.0","index_price":"1.0"}],"positions":[]}"#,
    )
    .unwrap();
    assert_eq!(sub_summary.margin_type(), &MarginType::SimpleCrossMargin);
    assert_eq!(sub_summary.spot_balances().len(), 1);

    let funding_summary: FundingAccountSummary = serde_json::from_str(
      r#"{"main_account_id":"acc-1","total_equity":"5000.0","spot_balances":[{"currency":"USDT","balance":"5000.0"}],"vault_investments":[{"vault_id":"v-1","num_lp_tokens":"100.0","share_price":"1.05"}]}"#,
    )
    .unwrap();
    assert_eq!(funding_summary.vault_investments().len(), 1);

    let agg_summary: AggregatedAccountSummary = serde_json::from_str(
      r#"{"main_account_id":"acc-1","total_equity":"20700.0","total_sub_account_equity":"15700.0","total_sub_account_available_balance":"11080.0","spot_balances":[],"vault_investments":[]}"#,
    )
    .unwrap();
    assert_eq!(
      agg_summary.total_sub_account_equity(),
      Some(Decimal::from_str("15700.0").unwrap())
    );

    let lev: InitialLeverageResult = serde_json::from_str(
      r#"{"instrument":"BTC_USDT_Perp","initial_leverage":"20","min_leverage":"1","max_leverage":"50"}"#,
    )
    .unwrap();
    assert_eq!(lev.initial_leverage(), Decimal::from(20_u32));

    let set_lev = SetInitialLeverageRequest::new(
      SubAccountId::new(8_289_849_667_772_468),
      InstrumentName::from_static("BTC_USDT_Perp"),
      Decimal::from(20_u32),
    );
    assert_eq!(
      serde_json::from_str::<SetInitialLeverageRequest>(&serde_json::to_string(&set_lev).unwrap())
        .unwrap(),
      set_lev
    );

    let set_mm = SetDeriskMmRatioRequest::new(
      SubAccountId::new(8_289_849_667_772_468),
      Decimal::from_str("1.5").unwrap(),
    );
    assert_eq!(
      serde_json::from_str::<SetDeriskMmRatioRequest>(&serde_json::to_string(&set_mm).unwrap())
        .unwrap(),
      set_mm
    );

    // Transfers, Deposits, Withdrawals, Vaults.
    let transfer_req = TransferRequest::new(
      AccountId::from_static("acc-1"),
      SubAccountId::MAIN,
      AccountId::from_static("acc-1"),
      SubAccountId::new(8_289_849_667_772_468),
      CurrencySymbol::from_static("USDT"),
      Decimal::ONE,
      sig.clone(),
    )
    .with_transfer_type(TransferType::Standard);
    let tr_rt: TransferRequest =
      serde_json::from_str(&serde_json::to_string(&transfer_req).unwrap()).unwrap();
    assert_eq!(tr_rt, transfer_req);

    let dep: DepositRecord = serde_json::from_str(
      r#"{"l_1_hash":"0x21c7d7a8e225cb146c80dc79bbe818f915536817f1343e974cfdbe2bfc952cf1","l_2_hash":"0x6de83999555f6236e5a56c86876defe00b4776c428ab5a4d7f997d290baaea10","to_account_id":"acc-1","currency":"USDT","num_tokens":"1000.0","initiated_time":"1797008000000000000","confirmed_time":"1797008100000000000","status":"COMPLETED"}"#,
    )
    .unwrap();
    assert_eq!(dep.status(), Some(&DepositStatus::Completed));

    let wd_req = WithdrawalRequest::new(
      AccountId::from_static("acc-1"),
      EvmAddress::from_static("0xc73c0c2538fd9b833d20933ccc88fdaa74fcb0d0"),
      CurrencySymbol::from_static("USDT"),
      Decimal::from(500_u32),
      sig.clone(),
    );
    let wd_rt: WithdrawalRequest =
      serde_json::from_str(&serde_json::to_string(&wd_req).unwrap()).unwrap();
    assert_eq!(wd_rt, wd_req);

    let wd_rec: WithdrawalRecord = serde_json::from_str(
      r#"{"tx_id":"wd-1","from_account_id":"acc-1","to_eth_address":"0xc73c0c2538fd9b833d20933ccc88fdaa74fcb0d0","currency":"USDT","num_tokens":"500.0","status":"PENDING"}"#,
    )
    .unwrap();
    assert_eq!(wd_rec.status(), Some(&WithdrawalStatus::Pending));

    let vault_inv = VaultInvestRequest::new(
      AccountId::from_static("acc-1"),
      crate::VaultId::from_static("v-1"),
      CurrencySymbol::from_static("USDT"),
      Decimal::from(1000_u32),
      sig,
    );
    let vi_rt: VaultInvestRequest =
      serde_json::from_str(&serde_json::to_string(&vault_inv).unwrap()).unwrap();
    assert_eq!(vi_rt, vault_inv);

    let _vs: VaultInvestorSummary = serde_json::from_str(
      r#"{"vault_id":"v-1","investor_id":"acc-1","num_lp_tokens":"950.0","share_price":"1.0526"}"#,
    )
    .unwrap();
    let _vq: VaultRedemptionQueueItem = serde_json::from_str(
      r#"{"investor_id":"acc-1","vault_id":"v-1","req_time":"1797008271045564077","shares":"100.0","is_automated_redeem":false}"#,
    )
    .unwrap();
    let _vh: VaultManagerInvestorHistoryItem = serde_json::from_str(
      r#"{"event_time":"1797008271045564077","off_chain_account_id":"acc-1","vault_id":"v-1","event_type":"INVEST","price":"1.05","size":"100.0"}"#,
    )
    .unwrap();
    let _tr: TransferRecord = serde_json::from_str(
      r#"{"tx_id":"tx-1","from_account_id":"acc-1","from_sub_account_id":"0","to_account_id":"acc-1","to_sub_account_id":"8289849667772468","currency":"USDT","num_tokens":"1.0","event_time":"1797008271045564077","transfer_type":"STANDARD"}"#,
    )
    .unwrap();
  }

  #[test]
  fn ws_live_ack_push_envelopes_and_out_of_order_keys() {
    // Live-verified §3.1 subscribe ACK.
    let live_ack = r#"{"jsonrpc":"2.0","result":{"stream":"v1.mini.s","subs":["BTC_USDT_Perp@500"],"unsubs":[],"num_snapshots":[1],"first_sequence_number":["260051"],"latest_sequence_number":["260050"]},"id":1,"method":"subscribe"}"#;
    let ack: WsSubscribeAck = serde_json::from_str(live_ack).unwrap();
    assert!(ack.is_ok());
    assert_eq!(ack.id(), WsJsonRpcId::new(1));
    assert_eq!(ack.method(), Some(WsMethod::Subscribe));
    let res = ack.result().unwrap();
    assert_eq!(res.stream(), WsStream::MiniSnapshot);
    assert_eq!(res.subs(), &[Utf8Bytes::from_static("BTC_USDT_Perp@500")]);
    assert_eq!(res.num_snapshots(), &[1_u32]);
    assert_eq!(res.first_sequence_number(), &[SequenceNumber::new(260_051)]);
    assert_eq!(
      res.latest_sequence_number(),
      &[SequenceNumber::new(260_050)]
    );

    // Subscribe request round-trip (normal + reversed key order + from_value).
    let sub_reversed = r#"{
      "params": {"selectors": ["BTC_USDT_Perp@500"], "stream": "v1.mini.s"},
      "id": "1",
      "method": "subscribe",
      "jsonrpc": "2.0"
    }"#;
    let sub_rev_parsed: WsJsonRpcRequest = serde_json::from_str(sub_reversed).unwrap();
    assert_eq!(sub_rev_parsed.method(), WsMethod::Subscribe);
    assert_eq!(sub_rev_parsed.id(), WsJsonRpcId::new(1));
    let sub_val: serde_json::Value = serde_json::from_str(sub_reversed).unwrap();
    assert_eq!(
      serde_json::from_value::<WsJsonRpcRequest>(sub_val).unwrap(),
      sub_rev_parsed
    );
    #[cfg(target_has_atomic = "ptr")]
    {
      let sub_req = WsJsonRpcRequest::subscribe(
        WsJsonRpcId::new(1),
        WsSubscribeParams::from_selectors(
          WsStream::MiniSnapshot,
          &[WsSelector::Rate(crate::ws::WsRateSelector::new(
            InstrumentName::from_static("BTC_USDT_Perp"),
            500,
          ))],
        ),
      );
      let sub_json = serde_json::to_string(&sub_req).unwrap();
      assert_eq!(
        serde_json::from_str::<WsJsonRpcRequest>(&sub_json).unwrap(),
        sub_req
      );
      assert_eq!(sub_rev_parsed, sub_req);
    }

    // WS trading RPC request (cancel_all_orders) with params before method.
    let cancel_all_rev = r#"{
      "params": {"sub_account_id": "8289849667772468"},
      "method": "v1/cancel_all_orders",
      "id": 9,
      "jsonrpc": "2.0"
    }"#;
    let cancel_all_req: WsJsonRpcRequest = serde_json::from_str(cancel_all_rev).unwrap();
    assert_eq!(cancel_all_req.method(), WsMethod::CancelAllOrders);
    assert_eq!(
      cancel_all_req,
      WsJsonRpcRequest::cancel_all_orders(
        WsJsonRpcId::new(9),
        CancelAllOrdersRequest::new(SubAccountId::new(8_289_849_667_772_468))
      )
    );

    let rpc_resp: WsJsonRpcResponse<AckResponse> = serde_json::from_str(
      r#"{"jsonrpc":"2.0","id":9,"method":"v1/cancel_all_orders","result":{"ack":true}}"#,
    )
    .unwrap();
    assert!(rpc_resp.is_ok());
    assert!(rpc_resp.into_result().unwrap().ack());

    // Live-verified §3.1 push envelope + WsPushMessage with out-of-order keys (feed before stream).
    let mini_push = r#"{
      "stream": "v1.mini.s",
      "selector": "BTC_USDT_Perp@500",
      "sequence_number": "0",
      "prev_sequence_number": "0",
      "feed": {
        "event_time": "1797008271045564077",
        "instrument": "BTC_USDT_Perp",
        "mark_price": "92400.5",
        "best_bid_price": "92400.0",
        "best_ask_price": "92401.0"
      }
    }"#;
    let env: WsPushEnvelope<MiniTicker> = serde_json::from_str(mini_push).unwrap();
    assert!(env.is_snapshot());
    assert!(env.is_contiguous_after(SequenceNumber::ZERO));
    assert_eq!(env.selector(), "BTC_USDT_Perp@500");

    let msg_stream: WsPushMessage = serde_json::from_str(mini_push).unwrap();
    assert!(msg_stream.is_snapshot());
    assert!(msg_stream.event().is_mini_snapshot());

    // serde_json::from_value sorts keys alphabetically: "feed" ALWAYS arrives before "stream"!
    let mini_val: serde_json::Value = serde_json::from_str(mini_push).unwrap();
    let msg_from_val: WsPushMessage = serde_json::from_value(mini_val).unwrap();
    assert_eq!(msg_from_val, msg_stream);

    // Explicit reversed private v1.state push.
    let state_reversed = r#"{
      "feed": {
        "order_id": "0x0102",
        "client_order_id": "23042",
        "order_state": {
          "status": "FILLED",
          "reject_reason": "UNSPECIFIED",
          "book_size": ["0.0"],
          "traded_size": ["1.0"],
          "update_time": "1797008271045564077",
          "avg_fill_price": ["92400.5"]
        }
      },
      "prev_sequence_number": "41",
      "selector": "8289849667772468",
      "sequence_number": "42",
      "stream": "v1.state"
    }"#;
    let state_msg: WsPushMessage = serde_json::from_str(state_reversed).unwrap();
    assert!(state_msg.is_contiguous_after(SequenceNumber::new(41)));
    assert_eq!(state_msg.stream(), WsStream::OrderState);
    assert_eq!(
      state_msg.event().unwrap_order_state_ref().order_id(),
      &OrderId::from_static("0x0102")
    );
    let state_rt: WsPushMessage =
      serde_json::from_str(&serde_json::to_string(&state_msg).unwrap()).unwrap();
    assert_eq!(state_rt, state_msg);

    // Duplicate `feed` in reversed order must still be rejected.
    let dup_feed = r#"{
      "feed": {"event_time": "1"},
      "stream": "v1.mini.d",
      "feed": {"event_time": "2"},
      "selector": "BTC_USDT_Perp@500",
      "sequence_number": "1"
    }"#;
    assert!(serde_json::from_str::<WsPushMessage>(dup_feed).is_err());

    // Private v1.cancel and v1.fill push decoding (via from_value = out-of-order keys).
    let cancel_val: serde_json::Value = serde_json::from_str(
      r#"{
        "stream": "v1.cancel",
        "selector": "8289849667772468",
        "sequence_number": "7",
        "prev_sequence_number": "6",
        "feed": {
          "sub_account_id": "8289849667772468",
          "client_order_id": "23042",
          "reason": "EXPIRED",
          "update_time": "1797008271045564077",
          "cancel_status": "EXPIRED"
        }
      }"#,
    )
    .unwrap();
    let cancel_msg: WsPushMessage = serde_json::from_value(cancel_val).unwrap();
    assert!(cancel_msg.event().is_cancel());
    assert_eq!(
      cancel_msg.event().unwrap_cancel_ref().cancel_status(),
      Some("EXPIRED")
    );

    let fill_val: serde_json::Value = serde_json::from_str(
      r#"{
        "stream": "v1.fill",
        "selector": "8289849667772468-BTC_USDT_Perp",
        "sequence_number": "8",
        "prev_sequence_number": "7",
        "feed": {
          "event_time": "1797008271045564077",
          "sub_account_id": "8289849667772468",
          "instrument": "BTC_USDT_Perp",
          "is_buyer": false,
          "is_taker": true,
          "size": "0.25",
          "price": "92400.0",
          "fee": "11.55",
          "trade_id": "236249667-2",
          "order_id": "0x0102",
          "venue": "RFQ",
          "is_rpi": false
        }
      }"#,
    )
    .unwrap();
    let fill_msg: WsPushMessage = serde_json::from_value(fill_val).unwrap();
    assert!(fill_msg.event().is_fill());
    assert_eq!(fill_msg.event().unwrap_fill_ref().venue(), Venue::Rfq);
  }

  #[test]
  fn strict_serde_policy_for_unknown_fields_buffered_maps_and_open_enums() {
    // Unknown field on struct.
    let extra_book_lvl = serde_json::from_str::<crate::rest::market::BookLevel>(
      r#"{"price":"92400.0","size":"1.0","num_orders":2,"extra":true}"#,
    );
    #[cfg(feature = "strict-serde")]
    assert!(extra_book_lvl.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(extra_book_lvl.is_ok());

    // Open enum rejects unknown variant under strict-serde and preserves Other under serde.
    let unknown_asset = serde_json::from_str::<AssetClass>(r#""VOLATILITY""#);
    #[cfg(feature = "strict-serde")]
    assert!(unknown_asset.is_err());
    #[cfg(not(feature = "strict-serde"))]
    {
      let parsed = unknown_asset.unwrap();
      assert!(parsed.is_other());
      assert_eq!(parsed.as_str(), "VOLATILITY");
      assert_eq!(serde_json::to_string(&parsed).unwrap(), r#""VOLATILITY""#);
    }

    let unknown_session = serde_json::from_str::<MarketSession>(r#""HOLIDAY""#);
    #[cfg(feature = "strict-serde")]
    assert!(unknown_session.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(unknown_session.unwrap().as_str(), "HOLIDAY");

    // Buffered inner WS feed map must still enforce strict-serde unknown fields & duplicates.
    let extra_inner = r#"{
      "feed": {
        "event_time": "1797008271045564077",
        "instrument": "BTC_USDT_Perp",
        "unexpected_field": 123
      },
      "selector": "BTC_USDT_Perp@500",
      "sequence_number": "1",
      "stream": "v1.mini.d"
    }"#;
    #[cfg(feature = "strict-serde")]
    assert!(serde_json::from_str::<WsPushMessage>(extra_inner).is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(serde_json::from_str::<WsPushMessage>(extra_inner).is_ok());

    let dup_inner = r#"{
      "feed": {
        "event_time": "1",
        "event_time": "2"
      },
      "selector": "BTC_USDT_Perp@500",
      "sequence_number": "1",
      "stream": "v1.mini.d"
    }"#;
    assert!(serde_json::from_str::<WsPushMessage>(dup_inner).is_err());

    // NonZeroAddress rejects zero address on deserialize.
    assert!(
      serde_json::from_str::<NonZeroAddress>(&std::format!(r#""{}""#, EvmAddress::ZERO_STR))
        .is_err()
    );
    let valid_b = serde_json::from_str::<BuilderFeeSpec>(
      r#"{"builder":"0xAbC1230001230001230001230001230001230001","fee":"0.001"}"#,
    )
    .unwrap();
    assert_eq!(valid_b.fee_centibeeps(), Some(10));

    // BuilderFeeSpec deserialization enforces try_new validation (negative, overflow, zero addr,
    // and strict-serde unknown fields).
    assert!(
      serde_json::from_str::<BuilderFeeSpec>(
        r#"{"builder":"0xAbC1230001230001230001230001230001230001","fee":"-0.01"}"#,
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<BuilderFeeSpec>(
        r#"{"builder":"0xAbC1230001230001230001230001230001230001","fee":"500000.0"}"#,
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<BuilderFeeSpec>(
        r#"{"builder":"0x0000000000000000000000000000000000000000","fee":"0.001"}"#,
      )
      .is_err()
    );
    let extra_builder = serde_json::from_str::<BuilderFeeSpec>(
      r#"{"builder":"0xAbC1230001230001230001230001230001230001","fee":"0.001","extra":true}"#,
    );
    #[cfg(feature = "strict-serde")]
    assert!(extra_builder.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(extra_builder.unwrap(), valid_b);
  }
}
