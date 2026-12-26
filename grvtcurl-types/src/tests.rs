use core::{mem::size_of, str::FromStr, time::Duration};
use std::string::ToString;

use crate::{
  CurrencyId, DayOfWeek, Decimal, Empty, Environment, ErrorCode, InvalidBuilderFeeError,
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

#[test]
fn core_decimal_ids_error_codes_and_closed_enum_coverage() {
  // Decimal from_parts, abs, zero/deep-shift floor_scaled_u64, TryFrom<&str>, Add, Sub, From<int>.
  let parts = Decimal::from_parts(12_345, 0, 0, false, 2);
  assert_eq!(parts.to_string(), "123.45");
  let neg_parts = Decimal::from_parts(500, 0, 0, true, 2);
  assert_eq!(neg_parts.to_string(), "-5.00");
  assert_eq!(neg_parts.abs(), Decimal::from_parts(500, 0, 0, false, 2));
  assert!(neg_parts.is_negative());
  assert!(Decimal::ZERO.is_zero());
  assert_eq!(Decimal::ZERO.floor_scaled_u64(9), Some(0));
  assert_eq!(
    Decimal::from_str_exact("0.0000000001")
      .unwrap()
      .floor_scaled_u64(-30),
    Some(0)
  );
  assert_eq!(Decimal::from(u64::MAX).floor_scaled_u64(9), None);
  assert_eq!(Decimal::try_from("123.45").unwrap(), parts);
  assert!(Decimal::try_from("bad").is_err());
  assert_eq!(Decimal::ONE + Decimal::TEN, Decimal::from(11_u8));
  assert_eq!(Decimal::TEN - Decimal::ONE, Decimal::from(9_u16));
  assert_eq!(
    Decimal::TEN.checked_div(Decimal::from(2_u32)),
    Some(Decimal::from(5_i8))
  );
  assert_eq!(
    Decimal::from(1_i16) + Decimal::from(2_i32),
    Decimal::from(3_i64)
  );
  assert_eq!(Decimal::from(4_u64).to_string(), "4");

  // ErrorCode constructors, conversions, Display, and auth checks.
  let code = ErrorCode::new(1003);
  assert_eq!(code, ErrorCode::from(1003_i32));
  assert_eq!(i32::from(code), 1003_i32);
  assert_eq!(code.to_string(), "1003");
  assert!(ErrorCode::HTTP_UNAUTHORIZED.is_auth_error());
  assert!(ErrorCode::FORBIDDEN.is_auth_error());
  assert!(!ErrorCode::NOT_FOUND.is_auth_error());

  // int_id_newtype! and str_int_id_newtype! conversions, Display, and FromStr.
  let nonce = Nonce::from(7_u32);
  assert_eq!(u32::from(nonce), 7_u32);
  assert_eq!(nonce.to_string(), "7");
  assert_eq!(Nonce::from_str("7").unwrap(), nonce);
  assert!(Nonce::from_str("nope").is_err());

  let cid = CurrencyId::from(3_u32);
  assert_eq!(u32::from(cid), 3_u32);
  assert_eq!(cid.to_string(), "3");
  assert_eq!(CurrencyId::from_str("3").unwrap(), CurrencyId::USDT);
  assert_eq!(CurrencyId::new(256).get(), 256);
  assert_eq!(CurrencyId::from_str("65535").unwrap().get(), 65_535);

  let sub = SubAccountId::from(42_u64);
  assert_eq!(u64::from(sub), 42_u64);
  let seq = SequenceNumber::from(5_u64);
  assert_eq!(u64::from(seq), 5_u64);
  assert_eq!(seq.to_string(), "5");
  assert_eq!(SequenceNumber::from_str("5").unwrap(), seq);

  // TimestampNs & TimestampMs conversions, Display, FromStr, and overflow bounds.
  let ns = TimestampNs::from(123_i64);
  assert_eq!(i64::from(ns), 123_i64);
  assert_eq!(ns.to_string(), "123");
  assert_eq!(TimestampNs::new(i64::MAX).checked_add_nanos(1), None);
  assert_eq!(TimestampNs::new(i64::MIN).checked_sub_nanos(1), None);

  let ms = TimestampMs::from(2_500_i64);
  assert_eq!(i64::from(ms), 2_500_i64);
  assert_eq!(ms.as_secs_trunc(), 2);
  assert!(!ms.is_zero());
  assert!(TimestampMs::ZERO.is_zero());
  assert_eq!(ms.to_string(), "2500");
  assert_eq!(TimestampMs::from_str("2500").unwrap(), ms);
  assert!(TimestampMs::from_str("bad").is_err());

  // Closed enum full variant coverage + closed_str_enum_impls! traits.
  for (wire, env) in [
    ("PROD", Environment::Mainnet),
    ("TESTNET", Environment::Testnet),
    ("STAGING", Environment::Staging),
    ("DEV", Environment::Dev),
  ] {
    assert_eq!(Environment::from_str(wire).unwrap(), env);
    assert_eq!(Environment::try_from(wire).unwrap(), env);
    assert_eq!(env.as_ref(), wire);
    assert!(!env.edge_host().is_empty());
    assert!(!env.market_data_host().is_empty());
    assert!(!env.trades_host().is_empty());
    assert!(!env.market_data_ws_url().is_empty());
    assert!(!env.trades_ws_url().is_empty());
    assert!(!env.market_data_lite_ws_url().is_empty());
    assert!(!env.trades_lite_ws_url().is_empty());
  }
  assert!(Environment::from_str("UNKNOWN").is_err());

  let venue = Venue::Orderbook;
  let venue_str: &str = "ORDERBOOK";
  assert_eq!(Venue::try_from(venue_str).unwrap(), venue);
  assert_eq!(venue.as_ref(), venue_str);
  assert!(<Venue as PartialEq<str>>::eq(&venue, venue_str));
  assert!(<Venue as PartialEq<&str>>::eq(&venue, &venue_str));
  assert!(<str as PartialEq<Venue>>::eq(venue_str, &venue));
  assert!(<&str as PartialEq<Venue>>::eq(&venue_str, &venue));

  assert!(TimeInForce::from_str("UNKNOWN").is_err());
  assert!(KlineInterval::from_str("UNKNOWN").is_err());
  assert!(KlineType::from_str("UNKNOWN").is_err());

  for (wire, tt) in [
    ("UNSPECIFIED", TriggerType::Unspecified),
    ("TAKE_PROFIT", TriggerType::TakeProfit),
    ("STOP_LOSS", TriggerType::StopLoss),
  ] {
    assert_eq!(TriggerType::from_str(wire).unwrap(), tt);
    assert_eq!(tt.as_str(), wire);
  }
  assert!(TriggerType::from_str("UNKNOWN").is_err());

  for (wire, tb) in [
    ("UNSPECIFIED", TriggerBy::Unspecified),
    ("INDEX", TriggerBy::Index),
    ("LAST", TriggerBy::Last),
    ("MID", TriggerBy::Mid),
    ("MARK", TriggerBy::Mark),
  ] {
    assert_eq!(TriggerBy::from_str(wire).unwrap(), tb);
    assert_eq!(tb.as_str(), wire);
  }
  assert!(TriggerBy::from_str("UNKNOWN").is_err());

  for (wire, method) in [
    ("subscribe", WsMethod::Subscribe),
    ("unsubscribe", WsMethod::Unsubscribe),
    ("v1/create_order", WsMethod::CreateOrder),
    ("v1/cancel_order", WsMethod::CancelOrder),
    ("v1/cancel_all_orders", WsMethod::CancelAllOrders),
    ("v1/cancel_on_disconnect", WsMethod::CancelOnDisconnect),
  ] {
    assert_eq!(WsMethod::from_str(wire).unwrap(), method);
    assert_eq!(method.as_str(), wire);
  }
  assert!(WsMethod::from_str("UNKNOWN").is_err());

  for (wire, stream, private, snap) in [
    ("v1.mini.s", WsStream::MiniSnapshot, false, true),
    ("v1.mini.d", WsStream::MiniDelta, false, false),
    ("v1.ticker.s", WsStream::TickerSnapshot, false, true),
    ("v1.ticker.d", WsStream::TickerDelta, false, false),
    ("v1.book.s", WsStream::BookSnapshot, false, true),
    ("v1.book.d", WsStream::BookDelta, false, false),
    ("v1.trade", WsStream::Trade, false, false),
    ("v1.candle", WsStream::Candle, false, false),
    ("v1.order", WsStream::Order, true, false),
    ("v1.state", WsStream::OrderState, true, false),
    ("v1.cancel", WsStream::Cancel, true, false),
    ("v1.position", WsStream::Position, true, false),
    ("v1.fill", WsStream::Fill, true, false),
    ("v1.transfer", WsStream::Transfer, true, false),
    ("v1.deposit", WsStream::Deposit, true, false),
    ("v1.withdrawal", WsStream::Withdrawal, true, false),
  ] {
    assert_eq!(WsStream::from_str(wire).unwrap(), stream);
    assert_eq!(stream.as_str(), wire);
    assert_eq!(stream.is_private(), private);
    assert_eq!(stream.is_public(), !private);
    assert_eq!(stream.is_snapshot_stream(), snap);
  }
  assert!(WsStream::from_str("v1.unknown").is_err());

  for (wire, day) in [
    ("MONDAY", DayOfWeek::Monday),
    ("TUESDAY", DayOfWeek::Tuesday),
    ("WEDNESDAY", DayOfWeek::Wednesday),
    ("THURSDAY", DayOfWeek::Thursday),
    ("FRIDAY", DayOfWeek::Friday),
    ("SATURDAY", DayOfWeek::Saturday),
    ("SUNDAY", DayOfWeek::Sunday),
  ] {
    assert_eq!(DayOfWeek::from_str(wire).unwrap(), day);
    assert_eq!(day.as_str(), wire);
  }
  assert!(DayOfWeek::from_str("FUNDAY").is_err());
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

    // Invalid stringified integer strings and unexpected JSON types.
    assert!(serde_json::from_str::<TimestampNs>(r#""not-a-ts""#).is_err());
    assert!(serde_json::from_str::<SubAccountId>(r#""not-a-sub""#).is_err());
    assert!(serde_json::from_str::<SequenceNumber>(r#""not-a-seq""#).is_err());
    assert!(serde_json::from_str::<Empty>("42").is_err());

    struct NoneDeserializer;

    impl<'de> serde::Deserializer<'de> for NoneDeserializer {
      type Error = serde::de::value::Error;

      fn deserialize_any<V: serde::de::Visitor<'de>>(
        self,
        visitor: V,
      ) -> Result<V::Value, Self::Error> {
        visitor.visit_none()
      }

      serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
      }
    }

    assert_eq!(
      <Empty as serde::Deserialize>::deserialize(NoneDeserializer).unwrap(),
      Empty
    );

    #[cfg(feature = "strict-serde")]
    {
      struct BadKeyMap;

      impl<'de> serde::de::MapAccess<'de> for BadKeyMap {
        type Error = serde::de::value::Error;

        fn next_key_seed<K: serde::de::DeserializeSeed<'de>>(
          &mut self,
          seed: K,
        ) -> Result<Option<K::Value>, Self::Error> {
          seed
            .deserialize(serde::de::value::U32Deserializer::<Self::Error>::new(1))
            .map(Some)
        }

        fn next_value_seed<V: serde::de::DeserializeSeed<'de>>(
          &mut self,
          _seed: V,
        ) -> Result<V::Value, Self::Error> {
          unreachable!()
        }
      }

      struct BadKeyMapDeserializer;

      impl<'de> serde::Deserializer<'de> for BadKeyMapDeserializer {
        type Error = serde::de::value::Error;

        fn deserialize_any<V: serde::de::Visitor<'de>>(
          self,
          visitor: V,
        ) -> Result<V::Value, Self::Error> {
          visitor.visit_map(BadKeyMap)
        }

        serde::forward_to_deserialize_any! {
          bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
          bytes byte_buf option unit unit_struct newtype_struct seq tuple
          tuple_struct map struct enum identifier ignored_any
        }
      }

      assert!(<Empty as serde::Deserialize>::deserialize(BadKeyMapDeserializer).is_err());
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use core::borrow::Borrow;
  use std::{format, string::String};

  use super::*;
  use crate::{
    AccountId, AssetClass, ClientOrderId, CurrencySymbol, Cursor, DepositStatus, EvmAddress,
    FundingType, HexBytes32, InstrumentHash, InstrumentName, InstrumentStatus, Kind, MarginType,
    MarketSession, NonZeroAddress, OrderRejectReason, OrderStatus, PaginatedResult, ResultEnvelope,
    SettlementPeriod, TransferType, VaultId, WithdrawalStatus,
    rest::{
      auth::{ApiKeyLoginRequest, SessionCredentials},
      market::{BookLevel, lite::LiteBookLevel},
      trading::{
        BuilderFeeSpec, Order, OrderLeg, OrderMetadata, Signature, VaultBurnTokensRequest,
        VaultInvestRequest, VaultRedeemCancelRequest, VaultRedeemRequest, VaultRequest,
      },
    },
    ws::{
      WsBookSnapshotSelector, WsCandleSelector, WsJsonRpcId, WsRateSelector, WsSelector,
      WsSubAccountSelector, WsTradeSelector,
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

  #[test]
  fn alloc_ids_envelopes_open_enums_vaults_and_selectors_coverage() {
    // Decimal TryFrom<String> and closed enum TryFrom<String>.
    assert_eq!(
      Decimal::try_from(String::from("42.5")).unwrap().to_string(),
      "42.5"
    );
    assert!(Decimal::try_from(String::from("nope")).is_err());
    assert_eq!(Venue::try_from(String::from("RFQ")).unwrap(), Venue::Rfq);
    assert!(Venue::try_from(String::from("BAD")).is_err());

    // string_id_newtype! traits and crate::utf8_from_string.
    let acc_owned = AccountId::from(String::from("acc-owned"));
    assert_eq!(acc_owned.as_str(), "acc-owned");
    let acc_utf8 = AccountId::from(Utf8Bytes::from_static("acc-1"));
    let acc_deref: &str = &acc_utf8;
    assert_eq!(acc_deref, "acc-1");
    assert_eq!(acc_utf8.as_ref(), "acc-1");
    assert_eq!(<AccountId as Borrow<str>>::borrow(&acc_utf8), "acc-1");
    assert_eq!(acc_utf8.to_string(), "acc-1");
    assert_eq!(AccountId::from_str("acc-1").unwrap(), acc_utf8);
    let acc_str: &str = "acc-1";
    assert!(<AccountId as PartialEq<str>>::eq(&acc_utf8, acc_str));
    assert!(<AccountId as PartialEq<&str>>::eq(&acc_utf8, &acc_str));
    assert!(<str as PartialEq<AccountId>>::eq(acc_str, &acc_utf8));
    assert!(<&str as PartialEq<AccountId>>::eq(&acc_str, &acc_utf8));
    assert_eq!(Utf8Bytes::from(acc_utf8.clone()).as_str(), "acc-1");
    assert_eq!(acc_utf8.into_inner().as_str(), "acc-1");

    // InstrumentHash, HexBytes32, EvmAddress, and NonZeroAddress validation & trait impls.
    assert!(InstrumentHash::try_from_utf8(Utf8Bytes::from_static("0x030501")).is_ok());
    assert!(InstrumentHash::try_from_utf8(Utf8Bytes::from_static("bad")).is_err());

    let hex32 = "0xb00512d986a718b15136a8ba23de1c1ec84bbdb9958629cbbe4909bae620bb04";
    assert!(HexBytes32::try_from_utf8(Utf8Bytes::from_static(hex32)).is_ok());
    assert!(HexBytes32::try_from_utf8(Utf8Bytes::from_static("0x1234")).is_err());
    assert!(HexBytes32::try_new("not-prefixed").is_err());

    let valid_addr = "0xAbC1230001230001230001230001230001230001";
    let evm = EvmAddress::try_new(valid_addr).unwrap();
    assert!(evm.is_valid());
    assert!(EvmAddress::try_new("bad-addr").is_err());
    assert!(!EvmAddress::from_static("bad-addr").is_valid());
    assert!(EvmAddress::try_from_utf8(Utf8Bytes::from_static(valid_addr)).is_ok());
    assert!(EvmAddress::try_from_utf8(Utf8Bytes::from_static("0x12")).is_err());
    assert!(!EvmAddress::is_zero_or_empty_str("0x1234"));
    assert!(!EvmAddress::is_zero_or_empty_str("abc"));
    assert!(EvmAddress::is_zero_or_empty_str("0X0000"));

    let nz = NonZeroAddress::try_from_utf8(Utf8Bytes::from_static(valid_addr)).unwrap();
    assert!(NonZeroAddress::try_from_utf8(Utf8Bytes::from_static(EvmAddress::ZERO_STR)).is_err());
    assert!(
      NonZeroAddress::try_from_address(EvmAddress::from_static(EvmAddress::ZERO_STR)).is_err()
    );
    let nz_deref: &str = &nz;
    assert_eq!(nz_deref, valid_addr);
    assert_eq!(nz.as_ref(), valid_addr);
    assert_eq!(<NonZeroAddress as Borrow<str>>::borrow(&nz), valid_addr);
    assert_eq!(nz.to_string(), valid_addr);
    assert_eq!(NonZeroAddress::from_str(valid_addr).unwrap(), nz);
    assert!(NonZeroAddress::from_str(EvmAddress::ZERO_STR).is_err());
    assert_eq!(NonZeroAddress::try_from(valid_addr).unwrap(), nz);
    assert_eq!(NonZeroAddress::try_from(evm.clone()).unwrap(), nz);
    assert_eq!(EvmAddress::from(nz.clone()), evm);
    assert_eq!(nz.into_inner().as_str(), valid_addr);

    // SessionCredentials overflow fallback in needs_refresh.
    let overflow_creds = SessionCredentials::new(
      "tok",
      AccountId::from_static("acc-1"),
      TimestampMs::new(i64::MIN),
    );
    assert!(overflow_creds.needs_refresh(TimestampMs::new(1), 60_000));

    // ResultEnvelope and PaginatedResult constructors and into_parts.
    let res_env = ResultEnvelope::new(42_u32);
    assert_eq!(res_env.result(), &42_u32);
    assert_eq!(res_env.into_result(), 42_u32);
    let page = PaginatedResult::new(42_u32, Some(Cursor::from_static("cur-1")));
    assert_eq!(
      page.into_parts(),
      (42_u32, Some(Cursor::from_static("cur-1")))
    );

    // LiteBookLevel -> BookLevel From conversion.
    let lite_lvl = LiteBookLevel::new(Decimal::TEN, Decimal::ONE, 3);
    assert_eq!(
      BookLevel::from(lite_lvl),
      BookLevel::new(Decimal::TEN, Decimal::ONE, 3)
    );

    // VaultRequest endpoint_path for all 4 variants.
    let sig = Signature::new(
      evm,
      HexBytes32::try_new(hex32).unwrap(),
      HexBytes32::try_new(hex32).unwrap(),
      27,
      TimestampNs::new(1_800_000_000_000_000_000),
      Nonce::new(1),
    );
    assert_eq!(
      VaultRequest::Invest(VaultInvestRequest::new(
        AccountId::from_static("acc-1"),
        VaultId::from_static("v-1"),
        CurrencySymbol::from_static("USDT"),
        Decimal::TEN,
        sig.clone(),
      ))
      .endpoint_path(),
      "/full/v1/vault_invest"
    );
    assert_eq!(
      VaultRequest::BurnTokens(VaultBurnTokensRequest::new(
        AccountId::from_static("acc-1"),
        VaultId::from_static("v-1"),
        CurrencySymbol::from_static("USDT"),
        Decimal::TEN,
        sig.clone(),
      ))
      .endpoint_path(),
      "/full/v1/vault_burn_tokens"
    );
    assert_eq!(
      VaultRequest::Redeem(VaultRedeemRequest::new(
        AccountId::from_static("acc-1"),
        VaultId::from_static("v-1"),
        CurrencySymbol::from_static("USDT"),
        Decimal::TEN,
        sig,
      ))
      .endpoint_path(),
      "/full/v1/vault_redeem"
    );

    // Open enum full variant round-trip and open_str_enum_impls! trait coverage.
    for (wire, val) in [
      ("PERPETUAL", Kind::Perpetual),
      ("FUTURE", Kind::Future),
      ("CALL", Kind::Call),
      ("PUT", Kind::Put),
      ("SPOT_SWAP", Kind::SpotSwap),
      ("STABLE_PERP", Kind::StablePerp),
    ] {
      assert_eq!(Kind::from(wire), val);
      assert_eq!(val.as_str(), wire);
    }
    assert_eq!(Kind::from("EXOTIC").as_str(), "EXOTIC");
    assert_eq!(Kind::Perpetual.to_string(), "PERPETUAL");
    assert_eq!(Kind::Future.as_ref(), "FUTURE");
    assert_eq!(Kind::from(Utf8Bytes::from_static("CALL")), Kind::Call);
    assert_eq!(
      Kind::from(Utf8Bytes::from_static("CUSTOM_U")).as_str(),
      "CUSTOM_U"
    );
    assert_eq!(Kind::from(String::from("PUT")), Kind::Put);
    assert_eq!(Kind::from(String::from("CUSTOM_S")).as_str(), "CUSTOM_S");
    assert_eq!(Kind::from_str("STABLE_PERP").unwrap(), Kind::StablePerp);
    let k = Kind::Perpetual;
    let k_str: &str = "PERPETUAL";
    assert!(<Kind as PartialEq<str>>::eq(&k, k_str));
    assert!(<Kind as PartialEq<&str>>::eq(&k, &k_str));
    assert!(<str as PartialEq<Kind>>::eq(k_str, &k));
    assert!(<&str as PartialEq<Kind>>::eq(&k_str, &k));

    for (wire, val) in [
      ("PERPETUAL", SettlementPeriod::Perpetual),
      ("DAILY", SettlementPeriod::Daily),
      ("WEEKLY", SettlementPeriod::Weekly),
      ("MONTHLY", SettlementPeriod::Monthly),
      ("QUARTERLY", SettlementPeriod::Quarterly),
    ] {
      assert_eq!(SettlementPeriod::from(wire), val);
      assert_eq!(val.as_str(), wire);
    }
    assert_eq!(SettlementPeriod::from("EXOTIC").as_str(), "EXOTIC");

    for (wire, val) in [
      ("CRYPTO", AssetClass::Crypto),
      ("COMMODITY", AssetClass::Commodity),
      ("EQUITY", AssetClass::Equity),
      ("FX", AssetClass::Fx),
      ("FOREX", AssetClass::Forex),
      ("INDEX", AssetClass::Index),
      ("RATES", AssetClass::Rates),
      ("EQUITY_NASDAQ", AssetClass::EquityNasdaq),
      ("EQUITY_NYSE", AssetClass::EquityNyse),
      ("EQUITY_KRX", AssetClass::EquityKrx),
      ("COMMODITY_CME", AssetClass::CommodityCme),
      ("PRE_IPO", AssetClass::PreIpo),
    ] {
      assert_eq!(AssetClass::from(wire), val);
      assert_eq!(val.as_str(), wire);
    }
    assert_eq!(AssetClass::from("EXOTIC").as_str(), "EXOTIC");

    for (wire, val) in [
      ("ACTIVE", InstrumentStatus::Active),
      ("PRE_OPEN", InstrumentStatus::PreOpen),
      ("PENDING", InstrumentStatus::Pending),
      ("POST_ONLY", InstrumentStatus::PostOnly),
      ("REDUCE_ONLY", InstrumentStatus::ReduceOnly),
      ("MAINTENANCE", InstrumentStatus::Maintenance),
      ("HALTED", InstrumentStatus::Halted),
      ("CLOSED", InstrumentStatus::Closed),
      ("DELISTED", InstrumentStatus::Delisted),
      ("EXPIRED", InstrumentStatus::Expired),
    ] {
      assert_eq!(InstrumentStatus::from(wire), val);
      assert_eq!(val.as_str(), wire);
    }
    assert_eq!(InstrumentStatus::from("EXOTIC").as_str(), "EXOTIC");

    for (wire, val) in [
      ("REGULAR", MarketSession::Regular),
      ("PRE_MARKET", MarketSession::PreMarket),
      ("AFTER_MARKET", MarketSession::AfterMarket),
      ("AFTER_HOURS", MarketSession::AfterHours),
      ("OVERNIGHT", MarketSession::Overnight),
      ("CLOSE", MarketSession::Close),
      ("CLOSED", MarketSession::Closed),
      ("CONTINUOUS", MarketSession::Continuous),
    ] {
      assert_eq!(MarketSession::from(wire), val);
      assert_eq!(val.as_str(), wire);
    }
    assert_eq!(MarketSession::from("EXOTIC").as_str(), "EXOTIC");

    assert_eq!(FundingType::from("REGULAR"), FundingType::Regular);
    assert_eq!(FundingType::Regular.as_str(), "REGULAR");
    assert_eq!(FundingType::from("EXOTIC").as_str(), "EXOTIC");

    for (wire, val) in [
      ("PENDING", OrderStatus::Pending),
      ("OPEN", OrderStatus::Open),
      ("FILLED", OrderStatus::Filled),
      ("REJECTED", OrderStatus::Rejected),
      ("CANCELLED", OrderStatus::Cancelled),
    ] {
      assert_eq!(OrderStatus::from(wire), val);
      assert_eq!(val.as_str(), wire);
    }
    assert_eq!(OrderStatus::from("EXOTIC").as_str(), "EXOTIC");

    for (wire, val) in [
      ("UNSPECIFIED", OrderRejectReason::Unspecified),
      ("CLIENT_CANCEL", OrderRejectReason::ClientCancel),
      ("CLIENT_BULK_CANCEL", OrderRejectReason::ClientBulkCancel),
      ("CLIENT_SESSION_END", OrderRejectReason::ClientSessionEnd),
      ("MARKET_CANCEL", OrderRejectReason::MarketCancel),
      ("IOC_CANCEL", OrderRejectReason::IocCancel),
      ("AON_CANCEL", OrderRejectReason::AonCancel),
      ("FOK_CANCEL", OrderRejectReason::FokCancel),
      ("EXPIRED", OrderRejectReason::Expired),
      ("FAIL_POST_ONLY", OrderRejectReason::FailPostOnly),
      ("FAIL_REDUCE_ONLY", OrderRejectReason::FailReduceOnly),
      ("MM_PROTECTION", OrderRejectReason::MmProtection),
      (
        "SELF_TRADE_PROTECTION",
        OrderRejectReason::SelfTradeProtection,
      ),
      (
        "SELF_MATCHED_SUBACCOUNT",
        OrderRejectReason::SelfMatchedSubaccount,
      ),
      (
        "OVERLAPPING_CLIENT_ORDER_ID",
        OrderRejectReason::OverlappingClientOrderId,
      ),
      ("BELOW_MARGIN", OrderRejectReason::BelowMargin),
      ("LIQUIDATION", OrderRejectReason::Liquidation),
      ("RISK_MANAGEMENT", OrderRejectReason::RiskManagement),
      ("INVALID_SIGNATURE", OrderRejectReason::InvalidSignature),
      ("PRICE_OUT_OF_BOUNDS", OrderRejectReason::PriceOutOfBounds),
    ] {
      assert_eq!(OrderRejectReason::from(wire), val);
      assert_eq!(val.as_str(), wire);
    }
    assert_eq!(OrderRejectReason::from("EXOTIC").as_str(), "EXOTIC");

    for (wire, val) in [
      ("UNSPECIFIED", TransferType::Unspecified),
      ("STANDARD", TransferType::Standard),
      ("FAST_ARB_DEPOSIT", TransferType::FastArbDeposit),
      ("FAST_ARB_WITHDRAWAL", TransferType::FastArbWithdrawal),
      (
        "NON_NATIVE_BRIDGE_DEPOSIT",
        TransferType::NonNativeBridgeDeposit,
      ),
      (
        "NON_NATIVE_BRIDGE_WITHDRAWAL",
        TransferType::NonNativeBridgeWithdrawal,
      ),
      ("VAULT_INVEST", TransferType::VaultInvest),
      ("VAULT_REDEEM", TransferType::VaultRedeem),
    ] {
      assert_eq!(TransferType::from(wire), val);
      assert_eq!(val.as_str(), wire);
    }
    assert_eq!(TransferType::from("EXOTIC").as_str(), "EXOTIC");

    for (wire, val) in [
      ("SIMPLE_CROSS_MARGIN", MarginType::SimpleCrossMargin),
      ("PORTFOLIO_CROSS_MARGIN", MarginType::PortfolioCrossMargin),
      ("ISOLATED_MARGIN", MarginType::IsolatedMargin),
    ] {
      assert_eq!(MarginType::from(wire), val);
      assert_eq!(val.as_str(), wire);
    }
    assert_eq!(MarginType::from("EXOTIC").as_str(), "EXOTIC");

    for (wire, val) in [
      ("PENDING", DepositStatus::Pending),
      ("COMPLETED", DepositStatus::Completed),
      ("FAILED", DepositStatus::Failed),
    ] {
      assert_eq!(DepositStatus::from(wire), val);
      assert_eq!(val.as_str(), wire);
    }
    assert_eq!(DepositStatus::from("EXOTIC").as_str(), "EXOTIC");

    for (wire, val) in [
      ("PENDING", WithdrawalStatus::Pending),
      ("COMPLETED", WithdrawalStatus::Completed),
      ("FAILED", WithdrawalStatus::Failed),
      ("CANCELLED", WithdrawalStatus::Cancelled),
    ] {
      assert_eq!(WithdrawalStatus::from(wire), val);
      assert_eq!(val.as_str(), wire);
    }
    assert_eq!(WithdrawalStatus::from("EXOTIC").as_str(), "EXOTIC");

    // WsJsonRpcId conversions and Display/FromStr.
    let rpc_id = WsJsonRpcId::from(99_u64);
    assert_eq!(u64::from(rpc_id), 99_u64);
    assert_eq!(rpc_id.to_string(), "99");
    assert_eq!(WsJsonRpcId::from_str("99").unwrap(), rpc_id);
    assert!(WsJsonRpcId::from_str("bad").is_err());

    // WsSelector Display for all variants plus Raw to_utf8_bytes.
    let inst = InstrumentName::from_static("BTC_USDT_Perp");
    let raw = WsSelector::Raw(Utf8Bytes::from_static("custom@1"));
    assert_eq!(raw.to_utf8_bytes().as_str(), "custom@1");
    assert_eq!(
      WsSelector::Rate(WsRateSelector::new(inst.clone(), 500)).to_string(),
      "BTC_USDT_Perp@500"
    );
    assert_eq!(
      WsSelector::BookSnapshot(WsBookSnapshotSelector::new(inst.clone(), 500, 10)).to_string(),
      "BTC_USDT_Perp@500-10"
    );
    assert_eq!(
      WsSelector::Trade(WsTradeSelector::new(inst.clone(), 50)).to_string(),
      "BTC_USDT_Perp@50"
    );
    assert_eq!(
      WsSelector::Candle(WsCandleSelector::new(
        inst.clone(),
        KlineInterval::Ci1m,
        KlineType::Trade,
      ))
      .to_string(),
      "BTC_USDT_Perp@CI_1_M-TRADE"
    );
    assert_eq!(
      WsSelector::SubAccount(WsSubAccountSelector::new(SubAccountId::new(123))).to_string(),
      "123"
    );
    assert_eq!(
      WsSelector::SubAccount(
        WsSubAccountSelector::new(SubAccountId::new(123)).with_instrument(inst)
      )
      .to_string(),
      "123-BTC_USDT_Perp"
    );
    assert_eq!(WsSelector::MainAccount.to_string(), "");
    assert_eq!(raw.to_string(), "custom@1");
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
      Some(&SettlementPeriod::Perpetual)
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

  enum TestDe {
    None,
    SomeU64(u64),
    Unit,
    NewtypeU64(u64),
    Bool(bool),
    I64(i64),
    U64(u64),
    I128(i128),
    U128(u128),
    F64(f64),
    Char(char),
    Str(&'static str),
    String(std::string::String),
    Bytes(&'static [u8]),
    ByteBuf(std::vec::Vec<u8>),
    EnumUnit(&'static str),
  }

  impl<'de> serde::Deserializer<'de> for TestDe {
    type Error = serde::de::value::Error;

    fn deserialize_any<V: serde::de::Visitor<'de>>(
      self,
      visitor: V,
    ) -> Result<V::Value, Self::Error> {
      match self {
        Self::None => visitor.visit_none(),
        Self::SomeU64(v) => visitor.visit_some(Self::U64(v)),
        Self::Unit => visitor.visit_unit(),
        Self::NewtypeU64(v) => visitor.visit_newtype_struct(Self::U64(v)),
        Self::Bool(v) => visitor.visit_bool(v),
        Self::I64(v) => visitor.visit_i64(v),
        Self::U64(v) => visitor.visit_u64(v),
        Self::I128(v) => visitor.visit_i128(v),
        Self::U128(v) => visitor.visit_u128(v),
        Self::F64(v) => visitor.visit_f64(v),
        Self::Char(v) => visitor.visit_char(v),
        Self::Str(v) => visitor.visit_str(v),
        Self::String(v) => visitor.visit_string(v),
        Self::Bytes(v) => visitor.visit_bytes(v),
        Self::ByteBuf(v) => visitor.visit_byte_buf(v),
        Self::EnumUnit(s) => {
          visitor.visit_enum(serde::de::value::StrDeserializer::<Self::Error>::new(s))
        }
      }
    }

    serde::forward_to_deserialize_any! {
      bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
      bytes byte_buf option unit unit_struct newtype_struct seq tuple
      tuple_struct map struct enum identifier ignored_any
    }
  }

  #[test]
  fn serde_utils_buffered_value_open_enums_and_lite_conversions() {
    use core::fmt;
    use std::{collections::BTreeMap, string::String, vec, vec::Vec};

    use serde::{Deserialize, Serialize, de::IntoDeserializer};

    use crate::{
      Cursor,
      rest::market::lite::LitePaginatedResult,
      utils::serde::{
        BufferedValue, opt_timestamp_ms_str_or_num, opt_u64_str_or_num, u64_str_or_num,
      },
    };

    // NonZeroAddress Serialize + expecting + visit_string (ok + err).
    let valid_addr = "0xAbC1230001230001230001230001230001230001";
    let nz = NonZeroAddress::try_new(valid_addr).unwrap();
    assert_eq!(
      serde_json::to_string(&nz).unwrap(),
      std::format!(r#""{valid_addr}""#)
    );
    assert!(serde_json::from_str::<NonZeroAddress>("123").is_err());
    assert_eq!(
      serde_json::from_value::<NonZeroAddress>(serde_json::Value::String(String::from(valid_addr)))
        .unwrap(),
      nz
    );
    assert!(
      serde_json::from_value::<NonZeroAddress>(serde_json::Value::String(String::from(
        EvmAddress::ZERO_STR
      )))
      .is_err()
    );

    // Open enum Visitor expecting + visit_string (known + unknown).
    assert!(serde_json::from_str::<Kind>("123").is_err());
    assert_eq!(
      serde_json::from_value::<Kind>(serde_json::Value::String(String::from("PERPETUAL"))).unwrap(),
      Kind::Perpetual
    );
    let unknown_kind =
      serde_json::from_value::<Kind>(serde_json::Value::String(String::from("EXOTIC_KIND")));
    #[cfg(feature = "strict-serde")]
    assert!(unknown_kind.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(unknown_kind.unwrap().as_str(), "EXOTIC_KIND");

    // LitePaginatedResult::into_parts and From<Lite*> conversions.
    let lite_page: LitePaginatedResult<ThinVec<LiteMiniTicker>> =
      serde_json::from_str(r#"{"r":[],"n":"cur-lite"}"#).unwrap();
    let (items, next) = lite_page.into_parts();
    assert!(items.is_empty());
    assert_eq!(next, Some(Cursor::from_static("cur-lite")));

    let lite_mini: LiteMiniTicker =
      serde_json::from_str(r#"{"i":"BTC_USDT_Perp","mp":"92400.5"}"#).unwrap();
    let full_mini: MiniTicker = MiniTicker::from(lite_mini);
    assert_eq!(
      full_mini.mark_price(),
      Some(Decimal::from_str("92400.5").unwrap())
    );

    let lite_ticker: LiteTicker =
      serde_json::from_str(r#"{"i":"BTC_USDT_Perp","mp":"92400.5"}"#).unwrap();
    let full_ticker: Ticker = Ticker::from(lite_ticker);
    assert_eq!(
      full_ticker.mark_price(),
      Some(Decimal::from_str("92400.5").unwrap())
    );

    #[cfg(target_has_atomic = "ptr")]
    {
      let lite_book: LiteOrderBook = serde_json::from_str(
        r#"{"et":"1797008271045564077","i":"BTC_USDT_Perp","b":[{"p":"92400.0","s":"2.5","no":3}],"a":[]}"#,
      )
      .unwrap();
      let full_book: OrderBook = OrderBook::from(lite_book);
      assert_eq!(full_book.bids().len(), 1);
    }

    // u64_str_or_num, opt_u64_str_or_num, and opt_timestamp_ms_str_or_num full codec coverage.
    #[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct NumCodecBox {
      #[serde(with = "u64_str_or_num")]
      req_u64: u64,
      #[serde(with = "opt_u64_str_or_num")]
      opt_u64: Option<u64>,
      #[serde(with = "opt_timestamp_ms_str_or_num")]
      opt_ts: Option<TimestampMs>,
    }

    let full_box = NumCodecBox {
      req_u64: 1_000_000,
      opt_u64: Some(42),
      opt_ts: Some(TimestampMs::new(-50)),
    };
    let full_json = serde_json::to_string(&full_box).unwrap();
    assert_eq!(
      full_json,
      r#"{"req_u64":"1000000","opt_u64":"42","opt_ts":"-50"}"#
    );
    assert_eq!(
      serde_json::from_str::<NumCodecBox>(&full_json).unwrap(),
      full_box
    );

    let none_box = NumCodecBox {
      req_u64: 0,
      opt_u64: None,
      opt_ts: None,
    };
    let none_json = serde_json::to_string(&none_box).unwrap();
    assert_eq!(none_json, r#"{"req_u64":"0","opt_u64":null,"opt_ts":null}"#);
    assert_eq!(
      serde_json::from_str::<NumCodecBox>(&none_json).unwrap(),
      none_box
    );

    // Error paths on u64_str_or_num and opt_timestamp_ms_str_or_num via serde_json.
    assert!(
      serde_json::from_str::<NumCodecBox>(r#"{"req_u64":"abc","opt_u64":null,"opt_ts":null}"#)
        .is_err()
    );
    assert!(
      serde_json::from_str::<NumCodecBox>(r#"{"req_u64":-1,"opt_u64":null,"opt_ts":null}"#)
        .is_err()
    );
    assert!(
      serde_json::from_str::<NumCodecBox>(r#"{"req_u64":true,"opt_u64":null,"opt_ts":null}"#)
        .is_err()
    );
    assert!(
      serde_json::from_str::<NumCodecBox>(r#"{"req_u64":1,"opt_u64":null,"opt_ts":"bad"}"#)
        .is_err()
    );
    assert!(
      serde_json::from_str::<NumCodecBox>(
        r#"{"req_u64":1,"opt_u64":null,"opt_ts":18446744073709551615}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<NumCodecBox>(r#"{"req_u64":1,"opt_u64":null,"opt_ts":true}"#).is_err()
    );
    let neg_ts: NumCodecBox =
      serde_json::from_str(r#"{"req_u64":1,"opt_u64":null,"opt_ts":-123}"#).unwrap();
    assert_eq!(neg_ts.opt_ts, Some(TimestampMs::new(-123)));

    // Direct Visitor calls on OptU64StrOrNumVisitor & OptI64StrOrNumVisitor via TestDe.
    assert_eq!(opt_u64_str_or_num::deserialize(TestDe::None).unwrap(), None);
    assert_eq!(opt_u64_str_or_num::deserialize(TestDe::Unit).unwrap(), None);
    assert_eq!(
      opt_u64_str_or_num::deserialize(TestDe::U64(7)).unwrap(),
      Some(7)
    );
    assert_eq!(
      opt_u64_str_or_num::deserialize(TestDe::I64(8)).unwrap(),
      Some(8)
    );
    assert!(opt_u64_str_or_num::deserialize(TestDe::I64(-1)).is_err());
    assert_eq!(
      opt_u64_str_or_num::deserialize(TestDe::Str("9")).unwrap(),
      Some(9)
    );
    assert!(opt_u64_str_or_num::deserialize(TestDe::Bool(true)).is_err());

    assert_eq!(
      opt_timestamp_ms_str_or_num::deserialize(TestDe::None).unwrap(),
      None
    );
    assert_eq!(
      opt_timestamp_ms_str_or_num::deserialize(TestDe::Unit).unwrap(),
      None
    );
    assert_eq!(
      opt_timestamp_ms_str_or_num::deserialize(TestDe::I64(-7)).unwrap(),
      Some(TimestampMs::new(-7))
    );
    assert_eq!(
      opt_timestamp_ms_str_or_num::deserialize(TestDe::U64(7)).unwrap(),
      Some(TimestampMs::new(7))
    );
    assert!(opt_timestamp_ms_str_or_num::deserialize(TestDe::U64(u64::MAX)).is_err());
    assert_eq!(
      opt_timestamp_ms_str_or_num::deserialize(TestDe::Str("11")).unwrap(),
      Some(TimestampMs::new(11))
    );
    assert!(opt_timestamp_ms_str_or_num::deserialize(TestDe::Bool(true)).is_err());

    // BufferedValue Deserialize + BufferedDeserializer across every primitive and compound variant.
    assert!(BufferedValue::deserialize(TestDe::EnumUnit("x")).is_err());

    let bv_none = BufferedValue::deserialize(TestDe::None).unwrap();
    assert_eq!(
      bv_none.deserialize_into::<(), serde::de::value::Error>(),
      Ok(())
    );
    let bv_unit = BufferedValue::deserialize(TestDe::Unit).unwrap();
    assert_eq!(
      bv_unit
        .deserialize_into::<Option<u64>, serde::de::value::Error>()
        .unwrap(),
      None
    );

    let bv_some = BufferedValue::deserialize(TestDe::SomeU64(5)).unwrap();
    assert_eq!(
      bv_some
        .deserialize_into::<Option<u64>, serde::de::value::Error>()
        .unwrap(),
      Some(5)
    );

    #[derive(Debug, PartialEq, Eq, Deserialize)]
    struct NewtypeU64(u64);

    let bv_nt = BufferedValue::deserialize(TestDe::NewtypeU64(6)).unwrap();
    assert_eq!(
      bv_nt
        .deserialize_into::<NewtypeU64, serde::de::value::Error>()
        .unwrap(),
      NewtypeU64(6)
    );

    assert!(
      BufferedValue::deserialize(TestDe::Bool(true))
        .unwrap()
        .deserialize_into::<bool, serde::de::value::Error>()
        .unwrap()
    );
    assert_eq!(
      BufferedValue::deserialize(TestDe::I64(-42))
        .unwrap()
        .deserialize_into::<i64, serde::de::value::Error>()
        .unwrap(),
      -42
    );
    assert_eq!(
      BufferedValue::deserialize(TestDe::U64(42))
        .unwrap()
        .deserialize_into::<u64, serde::de::value::Error>()
        .unwrap(),
      42
    );
    assert_eq!(
      BufferedValue::deserialize(TestDe::I128(-100))
        .unwrap()
        .deserialize_into::<i128, serde::de::value::Error>()
        .unwrap(),
      -100
    );
    assert_eq!(
      BufferedValue::deserialize(TestDe::U128(100))
        .unwrap()
        .deserialize_into::<u128, serde::de::value::Error>()
        .unwrap(),
      100
    );
    assert_eq!(
      BufferedValue::deserialize(TestDe::F64(1.5))
        .unwrap()
        .deserialize_into::<f64, serde::de::value::Error>()
        .unwrap()
        .to_bits(),
      1.5_f64.to_bits()
    );
    assert_eq!(
      BufferedValue::deserialize(TestDe::Char('z'))
        .unwrap()
        .deserialize_into::<char, serde::de::value::Error>()
        .unwrap(),
      'z'
    );
    assert_eq!(
      BufferedValue::deserialize(TestDe::Str("abc"))
        .unwrap()
        .deserialize_into::<String, serde::de::value::Error>()
        .unwrap(),
      "abc"
    );
    assert_eq!(
      BufferedValue::deserialize(TestDe::String(String::from("def")))
        .unwrap()
        .deserialize_into::<String, serde::de::value::Error>()
        .unwrap(),
      "def"
    );

    struct ByteBufHolder(Vec<u8>);

    impl<'de> Deserialize<'de> for ByteBufHolder {
      fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct BytesVisitor;
        impl serde::de::Visitor<'_> for BytesVisitor {
          type Value = ByteBufHolder;
          fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("bytes")
          }
          fn visit_byte_buf<E: serde::de::Error>(self, v: Vec<u8>) -> Result<Self::Value, E> {
            Ok(ByteBufHolder(v))
          }
        }
        deserializer.deserialize_byte_buf(BytesVisitor)
      }
    }

    assert_eq!(
      BufferedValue::deserialize(TestDe::Bytes(b"hi"))
        .unwrap()
        .deserialize_into::<ByteBufHolder, serde::de::value::Error>()
        .unwrap()
        .0,
      b"hi"
    );
    assert_eq!(
      BufferedValue::deserialize(TestDe::ByteBuf(vec![1, 2, 3]))
        .unwrap()
        .deserialize_into::<ByteBufHolder, serde::de::value::Error>()
        .unwrap()
        .0,
      vec![1, 2, 3]
    );

    let bv_seq = BufferedValue::Seq(vec![BufferedValue::U64(1), BufferedValue::U64(2)]);
    assert_eq!(
      bv_seq
        .deserialize_into::<Vec<u64>, serde::de::value::Error>()
        .unwrap(),
      vec![1, 2]
    );

    let bv_map = BufferedValue::Map(vec![(
      BufferedValue::Str(String::from("k")),
      BufferedValue::U64(3),
    )]);
    let decoded_map: BTreeMap<String, u64> = bv_map
      .deserialize_into::<BTreeMap<String, u64>, serde::de::value::Error>()
      .unwrap();
    assert_eq!(decoded_map.get("k"), Some(&3));

    #[derive(Debug, PartialEq, Eq, Deserialize)]
    enum SampleEnum {
      Unit,
      Wrapped(u64),
    }

    assert_eq!(
      BufferedValue::Str(String::from("Unit"))
        .deserialize_into::<SampleEnum, serde::de::value::Error>()
        .unwrap(),
      SampleEnum::Unit
    );
    assert_eq!(
      BufferedValue::Map(vec![(
        BufferedValue::Str(String::from("Wrapped")),
        BufferedValue::U64(9),
      )])
      .deserialize_into::<SampleEnum, serde::de::value::Error>()
      .unwrap(),
      SampleEnum::Wrapped(9)
    );
    assert!(
      BufferedValue::U64(9)
        .deserialize_into::<SampleEnum, serde::de::value::Error>()
        .is_err()
    );
    assert!(
      BufferedValue::U64(1)
        .deserialize_into::<serde::de::IgnoredAny, serde::de::value::Error>()
        .is_ok()
    );
    let de = <BufferedValue as IntoDeserializer<'_, serde::de::value::Error>>::into_deserializer(
      BufferedValue::U64(77),
    );
    assert_eq!(u64::deserialize(de).unwrap(), 77);
  }

  #[test]
  fn ws_rpc_all_methods_all_16_streams_and_error_paths() {
    use serde::Deserialize;

    use crate::ws::WsSubscribeParams;

    // WsJsonRpcId serde error branches and positive i64 path.
    assert!(serde_json::from_str::<WsJsonRpcId>("true").is_err());
    assert!(serde_json::from_str::<WsJsonRpcId>("-1").is_err());
    assert!(serde_json::from_str::<WsJsonRpcId>(r#""abc""#).is_err());
    assert_eq!(
      WsJsonRpcId::deserialize(TestDe::I64(42)).unwrap(),
      WsJsonRpcId::new(42)
    );

    // WsSubscribeAck::is_error and WsJsonRpcResponse::is_error.
    let ok_ack: WsSubscribeAck = serde_json::from_str(
      r#"{"jsonrpc":"2.0","id":1,"result":{"stream":"v1.mini.s","subs":["BTC_USDT_Perp@500"]}}"#,
    )
    .unwrap();
    assert!(!ok_ack.is_error());
    let err_ack: WsSubscribeAck = serde_json::from_str(
      r#"{"jsonrpc":"2.0","id":1,"error":{"code":1000,"message":"unauth","status":401}}"#,
    )
    .unwrap();
    assert!(err_ack.is_error());

    let ok_rpc: WsJsonRpcResponse<AckResponse> =
      serde_json::from_str(r#"{"jsonrpc":"2.0","id":2,"result":{"ack":true}}"#).unwrap();
    assert!(!ok_rpc.is_error());
    let err_rpc: WsJsonRpcResponse<AckResponse> = serde_json::from_str(
      r#"{"jsonrpc":"2.0","id":2,"error":{"code":1003,"message":"invalid","status":400}}"#,
    )
    .unwrap();
    assert!(err_rpc.is_error());

    // WsPushEnvelope without prev_sequence_number + into_feed.
    let no_prev_env: WsPushEnvelope<MiniTicker> = serde_json::from_str(
      r#"{"stream":"v1.mini.d","selector":"BTC_USDT_Perp@500","sequence_number":"5","feed":{"mark_price":"92400.5"}}"#,
    )
    .unwrap();
    assert!(!no_prev_env.is_contiguous_after(SequenceNumber::new(4)));
    assert_eq!(
      no_prev_env.into_feed().mark_price(),
      Some(Decimal::from_str("92400.5").unwrap())
    );

    // WsJsonRpcRequest round-trip across all 6 methods (streaming AND params-before-method buffered).
    let order_json = r#"{
      "sub_account_id": "8289849667772468",
      "is_market": false,
      "time_in_force": "GOOD_TILL_TIME",
      "post_only": true,
      "reduce_only": false,
      "legs": [{
        "instrument": "BTC_USDT_Perp",
        "size": "1.0",
        "limit_price": "68900.5",
        "is_buying_asset": true
      }],
      "signature": {
        "signer": "0xc73c0c2538fd9b833d20933ccc88fdaa74fcb0d0",
        "r": "0x604ecc3c80d8498e83fb28a77e950c370fb28af20b2f8766403f6d09facb7d2a",
        "s": "0x79f706de61c68cc14d7734594b5d8689df2b2a7b25951f9a3f61d799f4327ffc",
        "v": 28,
        "expiration": "1730800479321350000",
        "nonce": 828700936
      },
      "metadata": {"client_order_id": "23042"}
    }"#;
    let sample_order: Order = serde_json::from_str(order_json).unwrap();
    let sub_params = WsSubscribeParams::new(WsStream::MiniSnapshot, ThinVec::empty());
    let all_requests = [
      WsJsonRpcRequest::subscribe(WsJsonRpcId::new(1), sub_params.clone()),
      WsJsonRpcRequest::unsubscribe(WsJsonRpcId::new(2), sub_params),
      WsJsonRpcRequest::create_order(WsJsonRpcId::new(3), CreateOrderRequest::new(sample_order)),
      WsJsonRpcRequest::cancel_order(
        WsJsonRpcId::new(4),
        CancelOrderRequest::new(SubAccountId::new(1)).with_order_id(OrderId::from_static("0x1")),
      ),
      WsJsonRpcRequest::cancel_all_orders(
        WsJsonRpcId::new(5),
        CancelAllOrdersRequest::new(SubAccountId::new(1)),
      ),
      WsJsonRpcRequest::cancel_on_disconnect(
        WsJsonRpcId::new(6),
        CancelOnDisconnectRequest::new(SubAccountId::new(1))
          .with_countdown_time(TimestampMs::new(5_000)),
      ),
    ];

    for req in &all_requests {
      let wire = serde_json::to_string(req).unwrap();
      let decoded_stream: WsJsonRpcRequest = serde_json::from_str(&wire).unwrap();
      assert_eq!(&decoded_stream, req);

      let val: serde_json::Value = serde_json::from_str(&wire).unwrap();
      let params_str = serde_json::to_string(&val["params"]).unwrap();
      let id_num = req.id().get();
      let method_str = req.method().as_str();
      let reversed = std::format!(
        r#"{{"params":{params_str},"id":{id_num},"method":"{method_str}","jsonrpc":"2.0"}}"#
      );
      let decoded_buffered: WsJsonRpcRequest = serde_json::from_str(&reversed).unwrap();
      assert_eq!(&decoded_buffered, req);
    }

    // WsJsonRpcRequest error paths (expecting, duplicates, bad version, unknown, missing).
    assert!(serde_json::from_str::<WsJsonRpcRequest>("123").is_err());
    assert!(
      serde_json::from_str::<WsJsonRpcRequest>(
        r#"{"jsonrpc":"2.0","jsonrpc":"2.0","id":1,"method":"v1/cancel_all_orders","params":{"sub_account_id":"1"}}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsJsonRpcRequest>(
        r#"{"jsonrpc":"1.0","id":1,"method":"v1/cancel_all_orders","params":{"sub_account_id":"1"}}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsJsonRpcRequest>(
        r#"{"jsonrpc":"2.0","id":1,"id":2,"method":"v1/cancel_all_orders","params":{"sub_account_id":"1"}}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsJsonRpcRequest>(
        r#"{"jsonrpc":"2.0","id":1,"method":"v1/cancel_all_orders","method":"v1/cancel_all_orders","params":{"sub_account_id":"1"}}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsJsonRpcRequest>(
        r#"{"jsonrpc":"2.0","id":1,"method":"v1/cancel_all_orders","params":{"sub_account_id":"1"},"params":{"sub_account_id":"1"}}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsJsonRpcRequest>(
        r#"{"jsonrpc":"2.0","id":1,"method":"v1/cancel_all_orders"}"#
      )
      .is_err()
    );
    let req_extra = serde_json::from_str::<WsJsonRpcRequest>(
      r#"{"jsonrpc":"2.0","id":1,"method":"v1/cancel_all_orders","params":{"sub_account_id":"1"},"extra":true}"#,
    );
    #[cfg(feature = "strict-serde")]
    assert!(req_extra.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(req_extra.is_ok());

    // WsPushMessage across all 16 streams (streaming, Serialize, buffered from_value, into_event).
    let feed_cases: [(&str, WsStream, &str); 16] = [
      (
        "v1.mini.s",
        WsStream::MiniSnapshot,
        r#"{"event_time":"1797008271045564077","instrument":"BTC_USDT_Perp","mark_price":"92400.5"}"#,
      ),
      (
        "v1.mini.d",
        WsStream::MiniDelta,
        r#"{"event_time":"1797008271045564077","instrument":"BTC_USDT_Perp","mark_price":"92401.0"}"#,
      ),
      (
        "v1.ticker.s",
        WsStream::TickerSnapshot,
        r#"{"event_time":"1797008271045564077","instrument":"BTC_USDT_Perp","mark_price":"92400.5","status":"ACTIVE","session":"REGULAR"}"#,
      ),
      (
        "v1.ticker.d",
        WsStream::TickerDelta,
        r#"{"event_time":"1797008271045564077","instrument":"BTC_USDT_Perp","mark_price":"92401.0"}"#,
      ),
      (
        "v1.book.s",
        WsStream::BookSnapshot,
        r#"{"event_time":"1797008271045564077","instrument":"BTC_USDT_Perp","bids":[{"price":"92400.0","size":"1.5","num_orders":2}],"asks":[]}"#,
      ),
      (
        "v1.book.d",
        WsStream::BookDelta,
        r#"{"event_time":"1797008271045564077","instrument":"BTC_USDT_Perp","bids":[],"asks":[{"price":"92401.0","size":"2.0","num_orders":1}]}"#,
      ),
      (
        "v1.trade",
        WsStream::Trade,
        r#"{"event_time":"1797008271045564077","instrument":"BTC_USDT_Perp","is_taker_buyer":true,"size":"0.15","price":"92401.0","trade_id":"236249667-1","venue":"ORDERBOOK","is_rpi":false}"#,
      ),
      (
        "v1.candle",
        WsStream::Candle,
        r#"{"open_time":"1797001200000000000","close_time":"1797001260000000000","open":"92000.0","close":"92100.0","high":"92150.0","low":"91950.0","volume_b":"12.5","volume_q":"1150625.0","trades":42,"instrument":"BTC_USDT_Perp"}"#,
      ),
      ("v1.order", WsStream::Order, order_json),
      (
        "v1.state",
        WsStream::OrderState,
        r#"{"order_id":"0x0102","client_order_id":"23042","order_state":{"status":"FILLED","reject_reason":"UNSPECIFIED","book_size":["0.0"],"traded_size":["1.0"],"update_time":"1797008271045564077","avg_fill_price":["92400.5"]}}"#,
      ),
      (
        "v1.cancel",
        WsStream::Cancel,
        r#"{"sub_account_id":"8289849667772468","client_order_id":"23042","reason":"EXPIRED","update_time":"1797008271045564077","cancel_status":"EXPIRED"}"#,
      ),
      (
        "v1.position",
        WsStream::Position,
        r#"{"event_time":"1797008271045564077","sub_account_id":"8289849667772468","instrument":"BTC_USDT_Perp","size":"0.5","notional":"46200.0","entry_price":"91000.0","mark_price":"92400.0","unrealized_pnl":"700.0","realized_pnl":"-12.5"}"#,
      ),
      (
        "v1.fill",
        WsStream::Fill,
        r#"{"event_time":"1797008271045564077","sub_account_id":"8289849667772468","instrument":"BTC_USDT_Perp","is_buyer":false,"is_taker":true,"size":"0.25","price":"92400.0","fee":"11.55","trade_id":"236249667-2","order_id":"0x0102","venue":"RFQ","is_rpi":false}"#,
      ),
      (
        "v1.transfer",
        WsStream::Transfer,
        r#"{"tx_id":"tx-1","from_account_id":"acc-1","from_sub_account_id":"0","to_account_id":"acc-1","to_sub_account_id":"8289849667772468","currency":"USDT","num_tokens":"1.0","event_time":"1797008271045564077","transfer_type":"STANDARD"}"#,
      ),
      (
        "v1.deposit",
        WsStream::Deposit,
        r#"{"to_account_id":"acc-1","currency":"USDT","num_tokens":"1000.0","status":"COMPLETED"}"#,
      ),
      (
        "v1.withdrawal",
        WsStream::Withdrawal,
        r#"{"tx_id":"wd-1","from_account_id":"acc-1","to_eth_address":"0xc73c0c2538fd9b833d20933ccc88fdaa74fcb0d0","currency":"USDT","num_tokens":"500.0","status":"PENDING"}"#,
      ),
    ];

    for (idx, (stream_name, stream, feed_json)) in feed_cases.iter().enumerate() {
      let with_prev = (idx & 1) == 1;
      let json = if with_prev {
        std::format!(
          r#"{{"stream":"{stream_name}","selector":"sel-{idx}","sequence_number":"10","prev_sequence_number":"9","feed":{feed_json}}}"#
        )
      } else {
        std::format!(
          r#"{{"stream":"{stream_name}","selector":"sel-{idx}","sequence_number":"10","feed":{feed_json}}}"#
        )
      };
      let msg: WsPushMessage = serde_json::from_str(&json).unwrap();
      assert_eq!(msg.stream(), *stream);
      assert_eq!(msg.is_contiguous_after(SequenceNumber::new(9)), with_prev);
      let serialized = serde_json::to_string(&msg).unwrap();
      let val: serde_json::Value = serde_json::from_str(&serialized).unwrap();
      let buffered: WsPushMessage = serde_json::from_value(val).unwrap();
      assert_eq!(buffered, msg);
      assert_eq!(buffered.into_event().stream(), *stream);
    }

    // WsPushMessage error paths (expecting, duplicates, unknown, missing).
    assert!(serde_json::from_str::<WsPushMessage>("123").is_err());
    assert!(
      serde_json::from_str::<WsPushMessage>(
        r#"{"stream":"v1.mini.d","stream":"v1.mini.d","selector":"s","sequence_number":"1","feed":{}}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsPushMessage>(
        r#"{"stream":"v1.mini.d","selector":"s","selector":"s","sequence_number":"1","feed":{}}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsPushMessage>(
        r#"{"stream":"v1.mini.d","selector":"s","sequence_number":"1","sequence_number":"2","feed":{}}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsPushMessage>(
        r#"{"stream":"v1.mini.d","selector":"s","sequence_number":"1","prev_sequence_number":"0","prev_sequence_number":"0","feed":{}}"#
      )
      .is_err()
    );
    assert!(
      serde_json::from_str::<WsPushMessage>(
        r#"{"stream":"v1.mini.d","selector":"s","sequence_number":"1"}"#
      )
      .is_err()
    );
    let push_extra = serde_json::from_str::<WsPushMessage>(
      r#"{"stream":"v1.mini.d","selector":"s","sequence_number":"1","feed":{},"extra":1}"#,
    );
    #[cfg(feature = "strict-serde")]
    assert!(push_extra.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(push_extra.is_ok());
  }
}
