//! Closed and open protocol enumerations for GRVT REST and WebSocket APIs.

use core::time::Duration;

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

pub use crate::error::ErrorCode;
use crate::error::ParseEnumError;

/// GRVT deployment environment determining REST/WS hostnames and EIP-712 `chainId`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Environment {
  /// Production mainnet (`"PROD"`, EIP-712 `chainId = 325`).
  #[view(str = "PROD")]
  #[cfg_attr(feature = "serde", serde(rename = "PROD"))]
  Mainnet,
  /// Public testnet (`"TESTNET"`, EIP-712 `chainId = 326`).
  #[view(str = "TESTNET")]
  #[cfg_attr(feature = "serde", serde(rename = "TESTNET"))]
  Testnet,
  /// Staging environment (`"STAGING"`, SDK EIP-712 `chainId = 327`).
  #[view(str = "STAGING")]
  #[cfg_attr(feature = "serde", serde(rename = "STAGING"))]
  Staging,
  /// Development environment (`"DEV"`, EIP-712 `chainId = 327`).
  #[view(str = "DEV")]
  #[cfg_attr(feature = "serde", serde(rename = "DEV"))]
  Dev,
}

impl Environment {
  /// Returns the EIP-712 signing `chainId` for this environment (`325` Mainnet, `326` Testnet,
  /// `327` Staging/Dev).
  #[inline]
  pub const fn chain_id(self) -> u64 {
    match self {
      Self::Mainnet => 325,
      Self::Testnet => 326,
      Self::Staging | Self::Dev => 327,
    }
  }

  /// Returns the Edge / authentication base URL (`https://edge...`).
  #[inline]
  pub const fn edge_host(self) -> &'static str {
    match self {
      Self::Mainnet => "https://edge.grvt.io",
      Self::Testnet => "https://edge.testnet.grvt.io",
      Self::Staging => "https://edge.staging.gravitymarkets.io",
      Self::Dev => "https://edge.dev.gravitymarkets.io",
    }
  }

  /// Returns the public Market Data REST base URL (`https://market-data...`).
  #[inline]
  pub const fn market_data_host(self) -> &'static str {
    match self {
      Self::Mainnet => "https://market-data.grvt.io",
      Self::Testnet => "https://market-data.testnet.grvt.io",
      Self::Staging => "https://market-data.staging.gravitymarkets.io",
      Self::Dev => "https://market-data.dev.gravitymarkets.io",
    }
  }

  /// Returns the authenticated Trade Data REST base URL (`https://trades...`).
  #[inline]
  pub const fn trades_host(self) -> &'static str {
    match self {
      Self::Mainnet => "https://trades.grvt.io",
      Self::Testnet => "https://trades.testnet.grvt.io",
      Self::Staging => "https://trades.staging.gravitymarkets.io",
      Self::Dev => "https://trades.dev.gravitymarkets.io",
    }
  }

  /// Returns the canonical `/ws/full` public Market Data WebSocket URL.
  #[inline]
  pub const fn market_data_ws_url(self) -> &'static str {
    match self {
      Self::Mainnet => "wss://market-data.grvt.io/ws/full",
      Self::Testnet => "wss://market-data.testnet.grvt.io/ws/full",
      Self::Staging => "wss://market-data.staging.gravitymarkets.io/ws/full",
      Self::Dev => "wss://market-data.dev.gravitymarkets.io/ws/full",
    }
  }

  /// Returns the canonical `/ws/full` authenticated Trade Data WebSocket URL.
  #[inline]
  pub const fn trades_ws_url(self) -> &'static str {
    match self {
      Self::Mainnet => "wss://trades.grvt.io/ws/full",
      Self::Testnet => "wss://trades.testnet.grvt.io/ws/full",
      Self::Staging => "wss://trades.staging.gravitymarkets.io/ws/full",
      Self::Dev => "wss://trades.dev.gravitymarkets.io/ws/full",
    }
  }

  /// Returns the compact `/ws/lite` public Market Data WebSocket URL.
  #[inline]
  pub const fn market_data_lite_ws_url(self) -> &'static str {
    match self {
      Self::Mainnet => "wss://market-data.grvt.io/ws/lite",
      Self::Testnet => "wss://market-data.testnet.grvt.io/ws/lite",
      Self::Staging => "wss://market-data.staging.gravitymarkets.io/ws/lite",
      Self::Dev => "wss://market-data.dev.gravitymarkets.io/ws/lite",
    }
  }

  /// Returns the compact `/ws/lite` authenticated Trade Data WebSocket URL.
  #[inline]
  pub const fn trades_lite_ws_url(self) -> &'static str {
    match self {
      Self::Mainnet => "wss://trades.grvt.io/ws/lite",
      Self::Testnet => "wss://trades.testnet.grvt.io/ws/lite",
      Self::Staging => "wss://trades.staging.gravitymarkets.io/ws/lite",
      Self::Dev => "wss://trades.dev.gravitymarkets.io/ws/lite",
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "PROD" => Ok(Self::Mainnet),
      "TESTNET" => Ok(Self::Testnet),
      "STAGING" => Ok(Self::Staging),
      "DEV" => Ok(Self::Dev),
      _ => Err(ParseEnumError::new("Environment")),
    }
  }
}

closed_str_enum_impls!(Environment, ParseEnumError);

/// Execution venue supported by a GRVT instrument (`"ORDERBOOK"` or `"RFQ"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Venue {
  /// Central limit order book (`"ORDERBOOK"`).
  #[view(str = "ORDERBOOK")]
  #[cfg_attr(feature = "serde", serde(rename = "ORDERBOOK"))]
  Orderbook,
  /// Request-for-quote block-trade venue (`"RFQ"`).
  #[view(str = "RFQ")]
  #[cfg_attr(feature = "serde", serde(rename = "RFQ"))]
  Rfq,
}

impl Venue {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "ORDERBOOK" => Ok(Self::Orderbook),
      "RFQ" => Ok(Self::Rfq),
      _ => Err(ParseEnumError::new("Venue")),
    }
  }
}

closed_str_enum_impls!(Venue, ParseEnumError);

/// Order time-in-force policy with deterministic EIP-712 `uint8` encoding (`1..=5`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum TimeInForce {
  /// Good-till-time (`"GOOD_TILL_TIME"`, EIP-712 code `1`).
  #[view(str = "GOOD_TILL_TIME")]
  #[cfg_attr(feature = "serde", serde(rename = "GOOD_TILL_TIME"))]
  GoodTillTime,
  /// All-or-none for block trades (`"ALL_OR_NONE"`, EIP-712 code `2`).
  #[view(str = "ALL_OR_NONE")]
  #[cfg_attr(feature = "serde", serde(rename = "ALL_OR_NONE"))]
  AllOrNone,
  /// Immediate-or-cancel (`"IMMEDIATE_OR_CANCEL"`, EIP-712 code `3`).
  #[view(str = "IMMEDIATE_OR_CANCEL")]
  #[cfg_attr(feature = "serde", serde(rename = "IMMEDIATE_OR_CANCEL"))]
  ImmediateOrCancel,
  /// Fill-or-kill (`"FILL_OR_KILL"`, EIP-712 code `4`).
  #[view(str = "FILL_OR_KILL")]
  #[cfg_attr(feature = "serde", serde(rename = "FILL_OR_KILL"))]
  FillOrKill,
  /// Retail Price Improvement maker order (`"RETAIL_PRICE_IMPROVEMENT"`, EIP-712 code `5`).
  #[view(str = "RETAIL_PRICE_IMPROVEMENT")]
  #[cfg_attr(feature = "serde", serde(rename = "RETAIL_PRICE_IMPROVEMENT"))]
  RetailPriceImprovement,
}

impl TimeInForce {
  /// Returns the EIP-712 `uint8 timeInForce` discriminant (`1..=5`).
  #[inline]
  pub const fn eip712_code(self) -> u8 {
    match self {
      Self::GoodTillTime => 1,
      Self::AllOrNone => 2,
      Self::ImmediateOrCancel => 3,
      Self::FillOrKill => 4,
      Self::RetailPriceImprovement => 5,
    }
  }

  /// Decodes a [`TimeInForce`] from its EIP-712 `uint8` code (`1..=5`).
  #[inline]
  pub const fn from_eip712_code(code: u8) -> Option<Self> {
    match code {
      1 => Some(Self::GoodTillTime),
      2 => Some(Self::AllOrNone),
      3 => Some(Self::ImmediateOrCancel),
      4 => Some(Self::FillOrKill),
      5 => Some(Self::RetailPriceImprovement),
      _ => None,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "GOOD_TILL_TIME" => Ok(Self::GoodTillTime),
      "ALL_OR_NONE" => Ok(Self::AllOrNone),
      "IMMEDIATE_OR_CANCEL" => Ok(Self::ImmediateOrCancel),
      "FILL_OR_KILL" => Ok(Self::FillOrKill),
      "RETAIL_PRICE_IMPROVEMENT" => Ok(Self::RetailPriceImprovement),
      _ => Err(ParseEnumError::new("TimeInForce")),
    }
  }
}

closed_str_enum_impls!(TimeInForce, ParseEnumError);

/// Candlestick interval accepted by GRVT `/full/v1/kline` and `v1.candle` streams
/// (`CI_1_M`..`CI_4_W`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum KlineInterval {
  /// 1-minute bar (`"CI_1_M"`).
  #[view(str = "CI_1_M")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_1_M"))]
  Ci1m,
  /// 3-minute bar (`"CI_3_M"`).
  #[view(str = "CI_3_M")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_3_M"))]
  Ci3m,
  /// 5-minute bar (`"CI_5_M"`).
  #[view(str = "CI_5_M")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_5_M"))]
  Ci5m,
  /// 15-minute bar (`"CI_15_M"`).
  #[view(str = "CI_15_M")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_15_M"))]
  Ci15m,
  /// 30-minute bar (`"CI_30_M"`).
  #[view(str = "CI_30_M")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_30_M"))]
  Ci30m,
  /// 1-hour bar (`"CI_1_H"`).
  #[view(str = "CI_1_H")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_1_H"))]
  Ci1h,
  /// 2-hour bar (`"CI_2_H"`).
  #[view(str = "CI_2_H")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_2_H"))]
  Ci2h,
  /// 4-hour bar (`"CI_4_H"`).
  #[view(str = "CI_4_H")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_4_H"))]
  Ci4h,
  /// 6-hour bar (`"CI_6_H"`).
  #[view(str = "CI_6_H")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_6_H"))]
  Ci6h,
  /// 8-hour bar (`"CI_8_H"`).
  #[view(str = "CI_8_H")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_8_H"))]
  Ci8h,
  /// 12-hour bar (`"CI_12_H"`).
  #[view(str = "CI_12_H")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_12_H"))]
  Ci12h,
  /// 1-day bar (`"CI_1_D"`).
  #[view(str = "CI_1_D")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_1_D"))]
  Ci1d,
  /// 3-day bar (`"CI_3_D"`).
  #[view(str = "CI_3_D")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_3_D"))]
  Ci3d,
  /// 5-day bar (`"CI_5_D"`).
  #[view(str = "CI_5_D")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_5_D"))]
  Ci5d,
  /// 1-week bar (`"CI_1_W"`).
  #[view(str = "CI_1_W")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_1_W"))]
  Ci1w,
  /// 2-week bar (`"CI_2_W"`).
  #[view(str = "CI_2_W")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_2_W"))]
  Ci2w,
  /// 3-week bar (`"CI_3_W"`).
  #[view(str = "CI_3_W")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_3_W"))]
  Ci3w,
  /// 4-week bar (`"CI_4_W"`).
  #[view(str = "CI_4_W")]
  #[cfg_attr(feature = "serde", serde(rename = "CI_4_W"))]
  Ci4w,
}

impl KlineInterval {
  /// Returns the fixed [`Duration`] represented by this candlestick bucket.
  #[inline]
  pub const fn as_duration(self) -> Duration {
    let secs = match self {
      Self::Ci1m => 60,
      Self::Ci3m => 3 * 60,
      Self::Ci5m => 5 * 60,
      Self::Ci15m => 15 * 60,
      Self::Ci30m => 30 * 60,
      Self::Ci1h => 60 * 60,
      Self::Ci2h => 2 * 60 * 60,
      Self::Ci4h => 4 * 60 * 60,
      Self::Ci6h => 6 * 60 * 60,
      Self::Ci8h => 8 * 60 * 60,
      Self::Ci12h => 12 * 60 * 60,
      Self::Ci1d => 24 * 60 * 60,
      Self::Ci3d => 3 * 24 * 60 * 60,
      Self::Ci5d => 5 * 24 * 60 * 60,
      Self::Ci1w => 7 * 24 * 60 * 60,
      Self::Ci2w => 14 * 24 * 60 * 60,
      Self::Ci3w => 21 * 24 * 60 * 60,
      Self::Ci4w => 28 * 24 * 60 * 60,
    };
    Duration::from_secs(secs)
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "CI_1_M" => Ok(Self::Ci1m),
      "CI_3_M" => Ok(Self::Ci3m),
      "CI_5_M" => Ok(Self::Ci5m),
      "CI_15_M" => Ok(Self::Ci15m),
      "CI_30_M" => Ok(Self::Ci30m),
      "CI_1_H" => Ok(Self::Ci1h),
      "CI_2_H" => Ok(Self::Ci2h),
      "CI_4_H" => Ok(Self::Ci4h),
      "CI_6_H" => Ok(Self::Ci6h),
      "CI_8_H" => Ok(Self::Ci8h),
      "CI_12_H" => Ok(Self::Ci12h),
      "CI_1_D" => Ok(Self::Ci1d),
      "CI_3_D" => Ok(Self::Ci3d),
      "CI_5_D" => Ok(Self::Ci5d),
      "CI_1_W" => Ok(Self::Ci1w),
      "CI_2_W" => Ok(Self::Ci2w),
      "CI_3_W" => Ok(Self::Ci3w),
      "CI_4_W" => Ok(Self::Ci4w),
      _ => Err(ParseEnumError::new("KlineInterval")),
    }
  }
}

closed_str_enum_impls!(KlineInterval, ParseEnumError);

/// Candlestick price source accepted by GRVT `/full/v1/kline` and `v1.candle`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum KlineType {
  /// Executed trade prices (`"TRADE"`).
  #[view(str = "TRADE")]
  #[cfg_attr(feature = "serde", serde(rename = "TRADE"))]
  Trade,
  /// Mark price series (`"MARK"`).
  #[view(str = "MARK")]
  #[cfg_attr(feature = "serde", serde(rename = "MARK"))]
  Mark,
  /// Index price series (`"INDEX"`).
  #[view(str = "INDEX")]
  #[cfg_attr(feature = "serde", serde(rename = "INDEX"))]
  Index,
  /// Mid-book price series (`"MID"`).
  #[view(str = "MID")]
  #[cfg_attr(feature = "serde", serde(rename = "MID"))]
  Mid,
}

impl KlineType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "TRADE" => Ok(Self::Trade),
      "MARK" => Ok(Self::Mark),
      "INDEX" => Ok(Self::Index),
      "MID" => Ok(Self::Mid),
      _ => Err(ParseEnumError::new("KlineType")),
    }
  }
}

closed_str_enum_impls!(KlineType, ParseEnumError);

/// Conditional trigger category attached to `OrderMetadata`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum TriggerType {
  /// Unspecified trigger type (`"UNSPECIFIED"`).
  #[view(str = "UNSPECIFIED")]
  #[cfg_attr(feature = "serde", serde(rename = "UNSPECIFIED"))]
  Unspecified,
  /// Take-profit trigger (`"TAKE_PROFIT"`).
  #[view(str = "TAKE_PROFIT")]
  #[cfg_attr(feature = "serde", serde(rename = "TAKE_PROFIT"))]
  TakeProfit,
  /// Stop-loss trigger (`"STOP_LOSS"`).
  #[view(str = "STOP_LOSS")]
  #[cfg_attr(feature = "serde", serde(rename = "STOP_LOSS"))]
  StopLoss,
}

impl TriggerType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "UNSPECIFIED" => Ok(Self::Unspecified),
      "TAKE_PROFIT" => Ok(Self::TakeProfit),
      "STOP_LOSS" => Ok(Self::StopLoss),
      _ => Err(ParseEnumError::new("TriggerType")),
    }
  }
}

closed_str_enum_impls!(TriggerType, ParseEnumError);

/// Reference price benchmark used to evaluate a take-profit or stop-loss trigger.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum TriggerBy {
  /// Unspecified price benchmark (`"UNSPECIFIED"`).
  #[view(str = "UNSPECIFIED")]
  #[cfg_attr(feature = "serde", serde(rename = "UNSPECIFIED"))]
  Unspecified,
  /// Oracle index price (`"INDEX"`).
  #[view(str = "INDEX")]
  #[cfg_attr(feature = "serde", serde(rename = "INDEX"))]
  Index,
  /// Last traded price (`"LAST"`).
  #[view(str = "LAST")]
  #[cfg_attr(feature = "serde", serde(rename = "LAST"))]
  Last,
  /// Mid-book price (`"MID"`).
  #[view(str = "MID")]
  #[cfg_attr(feature = "serde", serde(rename = "MID"))]
  Mid,
  /// Mark price (`"MARK"`).
  #[view(str = "MARK")]
  #[cfg_attr(feature = "serde", serde(rename = "MARK"))]
  Mark,
}

impl TriggerBy {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "UNSPECIFIED" => Ok(Self::Unspecified),
      "INDEX" => Ok(Self::Index),
      "LAST" => Ok(Self::Last),
      "MID" => Ok(Self::Mid),
      "MARK" => Ok(Self::Mark),
      _ => Err(ParseEnumError::new("TriggerBy")),
    }
  }
}

closed_str_enum_impls!(TriggerBy, ParseEnumError);

/// JSON-RPC 2.0 method names supported on GRVT Market Data and Trade Data WebSockets.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WsMethod {
  /// Subscribe to one or more selectors on a stream (`"subscribe"`).
  #[view(str = "subscribe")]
  #[cfg_attr(feature = "serde", serde(rename = "subscribe"))]
  Subscribe,
  /// Unsubscribe from one or more selectors on a stream (`"unsubscribe"`).
  #[view(str = "unsubscribe")]
  #[cfg_attr(feature = "serde", serde(rename = "unsubscribe"))]
  Unsubscribe,
  /// Place an order over Trade WS JSON-RPC (`"v1/create_order"`).
  #[view(str = "v1/create_order")]
  #[cfg_attr(feature = "serde", serde(rename = "v1/create_order"))]
  CreateOrder,
  /// Cancel an order over Trade WS JSON-RPC (`"v1/cancel_order"`).
  #[view(str = "v1/cancel_order")]
  #[cfg_attr(feature = "serde", serde(rename = "v1/cancel_order"))]
  CancelOrder,
  /// Cancel all matching orders over Trade WS JSON-RPC (`"v1/cancel_all_orders"`).
  #[view(str = "v1/cancel_all_orders")]
  #[cfg_attr(feature = "serde", serde(rename = "v1/cancel_all_orders"))]
  CancelAllOrders,
  /// Configure cancel-on-disconnect over Trade WS JSON-RPC (`"v1/cancel_on_disconnect"`).
  #[view(str = "v1/cancel_on_disconnect")]
  #[cfg_attr(feature = "serde", serde(rename = "v1/cancel_on_disconnect"))]
  CancelOnDisconnect,
}

impl WsMethod {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "subscribe" => Ok(Self::Subscribe),
      "unsubscribe" => Ok(Self::Unsubscribe),
      "v1/create_order" => Ok(Self::CreateOrder),
      "v1/cancel_order" => Ok(Self::CancelOrder),
      "v1/cancel_all_orders" => Ok(Self::CancelAllOrders),
      "v1/cancel_on_disconnect" => Ok(Self::CancelOnDisconnect),
      _ => Err(ParseEnumError::new("WsMethod")),
    }
  }
}

closed_str_enum_impls!(WsMethod, ParseEnumError);

/// GRVT WebSocket `v1.*` channel identifiers across Market Data (8 public) and Trade Data
/// (8 private) hosts.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WsStream {
  /// Public mini-ticker snapshot stream (`"v1.mini.s"`).
  #[view(str = "v1.mini.s")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.mini.s"))]
  MiniSnapshot,
  /// Public mini-ticker delta stream (`"v1.mini.d"`).
  #[view(str = "v1.mini.d")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.mini.d"))]
  MiniDelta,
  /// Public full ticker snapshot stream (`"v1.ticker.s"`).
  #[view(str = "v1.ticker.s")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.ticker.s"))]
  TickerSnapshot,
  /// Public full ticker delta stream (`"v1.ticker.d"`).
  #[view(str = "v1.ticker.d")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.ticker.d"))]
  TickerDelta,
  /// Public order book snapshot stream (`"v1.book.s"`).
  #[view(str = "v1.book.s")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.book.s"))]
  BookSnapshot,
  /// Public order book delta stream (`"v1.book.d"`).
  #[view(str = "v1.book.d")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.book.d"))]
  BookDelta,
  /// Public executed trades stream (`"v1.trade"`).
  #[view(str = "v1.trade")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.trade"))]
  Trade,
  /// Public candlestick stream (`"v1.candle"`).
  #[view(str = "v1.candle")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.candle"))]
  Candle,
  /// Private order creation / update stream (`"v1.order"`).
  #[view(str = "v1.order")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.order"))]
  Order,
  /// Private order state transition stream (`"v1.state"`).
  #[view(str = "v1.state")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.state"))]
  OrderState,
  /// Private TTL cancel expiry notification stream (`"v1.cancel"`).
  #[view(str = "v1.cancel")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.cancel"))]
  Cancel,
  /// Private position update stream (`"v1.position"`).
  #[view(str = "v1.position")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.position"))]
  Position,
  /// Private trade fill execution stream (`"v1.fill"`).
  #[view(str = "v1.fill")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.fill"))]
  Fill,
  /// Private internal transfer stream (`"v1.transfer"`).
  #[view(str = "v1.transfer")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.transfer"))]
  Transfer,
  /// Private deposit notification stream (`"v1.deposit"`).
  #[view(str = "v1.deposit")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.deposit"))]
  Deposit,
  /// Private withdrawal notification stream (`"v1.withdrawal"`).
  #[view(str = "v1.withdrawal")]
  #[cfg_attr(feature = "serde", serde(rename = "v1.withdrawal"))]
  Withdrawal,
}

impl WsStream {
  /// Returns `true` if this stream is hosted on the authenticated Trade Data WebSocket
  /// (`wss://trades.grvt.io/ws/full`).
  #[inline]
  pub const fn is_private(self) -> bool {
    matches!(
      self,
      Self::Order
        | Self::OrderState
        | Self::Cancel
        | Self::Position
        | Self::Fill
        | Self::Transfer
        | Self::Deposit
        | Self::Withdrawal
    )
  }

  /// Returns `true` if this stream is hosted on the public Market Data WebSocket
  /// (`wss://market-data.grvt.io/ws/full`).
  #[inline]
  pub const fn is_public(self) -> bool {
    !self.is_private()
  }

  /// Returns `true` if this stream emits full snapshots (`*.s`).
  #[inline]
  pub const fn is_snapshot_stream(self) -> bool {
    matches!(
      self,
      Self::MiniSnapshot | Self::TickerSnapshot | Self::BookSnapshot
    )
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "v1.mini.s" => Ok(Self::MiniSnapshot),
      "v1.mini.d" => Ok(Self::MiniDelta),
      "v1.ticker.s" => Ok(Self::TickerSnapshot),
      "v1.ticker.d" => Ok(Self::TickerDelta),
      "v1.book.s" => Ok(Self::BookSnapshot),
      "v1.book.d" => Ok(Self::BookDelta),
      "v1.trade" => Ok(Self::Trade),
      "v1.candle" => Ok(Self::Candle),
      "v1.order" => Ok(Self::Order),
      "v1.state" => Ok(Self::OrderState),
      "v1.cancel" => Ok(Self::Cancel),
      "v1.position" => Ok(Self::Position),
      "v1.fill" => Ok(Self::Fill),
      "v1.transfer" => Ok(Self::Transfer),
      "v1.deposit" => Ok(Self::Deposit),
      "v1.withdrawal" => Ok(Self::Withdrawal),
      _ => Err(ParseEnumError::new("WsStream")),
    }
  }
}

closed_str_enum_impls!(WsStream, ParseEnumError);

/// Day of the week used by GRVT instrument schedules (for example, `Instrument::triple_swap_day`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum DayOfWeek {
  /// Monday (`"MONDAY"`).
  #[view(str = "MONDAY")]
  #[cfg_attr(feature = "serde", serde(rename = "MONDAY"))]
  Monday,
  /// Tuesday (`"TUESDAY"`).
  #[view(str = "TUESDAY")]
  #[cfg_attr(feature = "serde", serde(rename = "TUESDAY"))]
  Tuesday,
  /// Wednesday (`"WEDNESDAY"`).
  #[view(str = "WEDNESDAY")]
  #[cfg_attr(feature = "serde", serde(rename = "WEDNESDAY"))]
  Wednesday,
  /// Thursday (`"THURSDAY"`).
  #[view(str = "THURSDAY")]
  #[cfg_attr(feature = "serde", serde(rename = "THURSDAY"))]
  Thursday,
  /// Friday (`"FRIDAY"`).
  #[view(str = "FRIDAY")]
  #[cfg_attr(feature = "serde", serde(rename = "FRIDAY"))]
  Friday,
  /// Saturday (`"SATURDAY"`).
  #[view(str = "SATURDAY")]
  #[cfg_attr(feature = "serde", serde(rename = "SATURDAY"))]
  Saturday,
  /// Sunday (`"SUNDAY"`).
  #[view(str = "SUNDAY")]
  #[cfg_attr(feature = "serde", serde(rename = "SUNDAY"))]
  Sunday,
}

impl DayOfWeek {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "MONDAY" => Ok(Self::Monday),
      "TUESDAY" => Ok(Self::Tuesday),
      "WEDNESDAY" => Ok(Self::Wednesday),
      "THURSDAY" => Ok(Self::Thursday),
      "FRIDAY" => Ok(Self::Friday),
      "SATURDAY" => Ok(Self::Saturday),
      "SUNDAY" => Ok(Self::Sunday),
      _ => Err(ParseEnumError::new("DayOfWeek")),
    }
  }
}

closed_str_enum_impls!(DayOfWeek, ParseEnumError);

/// Derivative or spot instrument kind (`"PERPETUAL"`, `"FUTURE"`, `"CALL"`, `"PUT"`,
/// `"SPOT_SWAP"`, `"STABLE_PERP"`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum Kind {
  /// Linear perpetual futures (`"PERPETUAL"`).
  Perpetual,
  /// Dated futures contract (`"FUTURE"`).
  Future,
  /// Call option (`"CALL"`).
  Call,
  /// Put option (`"PUT"`).
  Put,
  /// Spot swap instrument (`"SPOT_SWAP"`).
  SpotSwap,
  /// Stable-funding perpetual (`"STABLE_PERP"`).
  StablePerp,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Kind {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Perpetual => "PERPETUAL",
      Self::Future => "FUTURE",
      Self::Call => "CALL",
      Self::Put => "PUT",
      Self::SpotSwap => "SPOT_SWAP",
      Self::StablePerp => "STABLE_PERP",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "PERPETUAL" => Some(Self::Perpetual),
      "FUTURE" => Some(Self::Future),
      "CALL" => Some(Self::Call),
      "PUT" => Some(Self::Put),
      "SPOT_SWAP" => Some(Self::SpotSwap),
      "STABLE_PERP" => Some(Self::StablePerp),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(Kind, "an instrument kind string");

/// Instrument settlement cadence (`"PERPETUAL"`, `"DAILY"`, `"WEEKLY"`, `"MONTHLY"`, `"QUARTERLY"`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum SettlementPeriod {
  /// Perpetual funding settlement (`"PERPETUAL"`).
  Perpetual,
  /// Daily expiry (`"DAILY"`).
  Daily,
  /// Weekly expiry (`"WEEKLY"`).
  Weekly,
  /// Monthly expiry (`"MONTHLY"`).
  Monthly,
  /// Quarterly expiry (`"QUARTERLY"`).
  Quarterly,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl SettlementPeriod {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Perpetual => "PERPETUAL",
      Self::Daily => "DAILY",
      Self::Weekly => "WEEKLY",
      Self::Monthly => "MONTHLY",
      Self::Quarterly => "QUARTERLY",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "PERPETUAL" => Some(Self::Perpetual),
      "DAILY" => Some(Self::Daily),
      "WEEKLY" => Some(Self::Weekly),
      "MONTHLY" => Some(Self::Monthly),
      "QUARTERLY" => Some(Self::Quarterly),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(SettlementPeriod, "a settlement period string");

/// Underlying asset class (`"CRYPTO"`, `"COMMODITY"`, `"EQUITY"`, `"FX"`, `"FOREX"`, `"INDEX"`,
/// `"RATES"`, `"EQUITY_NASDAQ"`, `"EQUITY_NYSE"`, `"EQUITY_KRX"`, `"COMMODITY_CME"`,
/// `"PRE_IPO"`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum AssetClass {
  /// Cryptocurrency underlying (`"CRYPTO"`).
  Crypto,
  /// Commodity / metals / energy underlying (`"COMMODITY"`).
  Commodity,
  /// RWA equity underlying (`"EQUITY"`).
  Equity,
  /// Foreign exchange currency pair (`"FX"`).
  Fx,
  /// Foreign exchange underlying (`"FOREX"`).
  Forex,
  /// Equity or macro index underlying (`"INDEX"`).
  Index,
  /// Interest rate underlying (`"RATES"`).
  Rates,
  /// NASDAQ-listed equity underlying (`"EQUITY_NASDAQ"`).
  EquityNasdaq,
  /// NYSE / NYSE Arca-listed equity or ETF underlying (`"EQUITY_NYSE"`).
  EquityNyse,
  /// Korea Exchange (KRX)-listed equity underlying (`"EQUITY_KRX"`).
  EquityKrx,
  /// CME-traded commodity underlying (`"COMMODITY_CME"`).
  CommodityCme,
  /// Pre-IPO equity underlying (`"PRE_IPO"`).
  PreIpo,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl AssetClass {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Crypto => "CRYPTO",
      Self::Commodity => "COMMODITY",
      Self::Equity => "EQUITY",
      Self::Fx => "FX",
      Self::Forex => "FOREX",
      Self::Index => "INDEX",
      Self::Rates => "RATES",
      Self::EquityNasdaq => "EQUITY_NASDAQ",
      Self::EquityNyse => "EQUITY_NYSE",
      Self::EquityKrx => "EQUITY_KRX",
      Self::CommodityCme => "COMMODITY_CME",
      Self::PreIpo => "PRE_IPO",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "CRYPTO" => Some(Self::Crypto),
      "COMMODITY" => Some(Self::Commodity),
      "EQUITY" => Some(Self::Equity),
      "FX" => Some(Self::Fx),
      "FOREX" => Some(Self::Forex),
      "INDEX" => Some(Self::Index),
      "RATES" => Some(Self::Rates),
      "EQUITY_NASDAQ" => Some(Self::EquityNasdaq),
      "EQUITY_NYSE" => Some(Self::EquityNyse),
      "EQUITY_KRX" => Some(Self::EquityKrx),
      "COMMODITY_CME" => Some(Self::CommodityCme),
      "PRE_IPO" => Some(Self::PreIpo),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(AssetClass, "an asset class string");

/// Instrument trading lifecycle status on `Instrument` and `Ticker`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum InstrumentStatus {
  /// Open for normal trading (`"ACTIVE"`).
  Active,
  /// Scheduled pre-open state (`"PRE_OPEN"`).
  PreOpen,
  /// Created but not yet open for trading (`"PENDING"`).
  Pending,
  /// Post-only maker orders allowed (`"POST_ONLY"`).
  PostOnly,
  /// Only position-reducing orders allowed (`"REDUCE_ONLY"`).
  ReduceOnly,
  /// Temporarily paused for scheduled maintenance (`"MAINTENANCE"`).
  Maintenance,
  /// Temporarily halted (`"HALTED"`).
  Halted,
  /// Closed outside market session (`"CLOSED"`).
  Closed,
  /// Delisted instrument (`"DELISTED"`).
  Delisted,
  /// Settled / expired dated instrument (`"EXPIRED"`).
  Expired,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl InstrumentStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Active => "ACTIVE",
      Self::PreOpen => "PRE_OPEN",
      Self::Pending => "PENDING",
      Self::PostOnly => "POST_ONLY",
      Self::ReduceOnly => "REDUCE_ONLY",
      Self::Maintenance => "MAINTENANCE",
      Self::Halted => "HALTED",
      Self::Closed => "CLOSED",
      Self::Delisted => "DELISTED",
      Self::Expired => "EXPIRED",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "ACTIVE" => Some(Self::Active),
      "PRE_OPEN" => Some(Self::PreOpen),
      "PENDING" => Some(Self::Pending),
      "POST_ONLY" => Some(Self::PostOnly),
      "REDUCE_ONLY" => Some(Self::ReduceOnly),
      "MAINTENANCE" => Some(Self::Maintenance),
      "HALTED" => Some(Self::Halted),
      "CLOSED" => Some(Self::Closed),
      "DELISTED" => Some(Self::Delisted),
      "EXPIRED" => Some(Self::Expired),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(InstrumentStatus, "an instrument status string");

/// Market trading session emitted on `Ticker` and RWA instruments (`"REGULAR"`, `"PRE_MARKET"`,
/// `"AFTER_MARKET"`, `"AFTER_HOURS"`, `"OVERNIGHT"`, `"CLOSE"`, `"CLOSED"`, `"CONTINUOUS"`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum MarketSession {
  /// Regular market session (`"REGULAR"`).
  Regular,
  /// Pre-market session (`"PRE_MARKET"`).
  PreMarket,
  /// Extended after-market session (`"AFTER_MARKET"`).
  AfterMarket,
  /// After-hours session (`"AFTER_HOURS"`).
  AfterHours,
  /// Overnight session (`"OVERNIGHT"`).
  Overnight,
  /// Market closed outside trading window (`"CLOSE"`).
  Close,
  /// Market closed (`"CLOSED"`).
  Closed,
  /// Continuous 24/7 session (`"CONTINUOUS"`).
  Continuous,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl MarketSession {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Regular => "REGULAR",
      Self::PreMarket => "PRE_MARKET",
      Self::AfterMarket => "AFTER_MARKET",
      Self::AfterHours => "AFTER_HOURS",
      Self::Overnight => "OVERNIGHT",
      Self::Close => "CLOSE",
      Self::Closed => "CLOSED",
      Self::Continuous => "CONTINUOUS",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "REGULAR" => Some(Self::Regular),
      "PRE_MARKET" => Some(Self::PreMarket),
      "AFTER_MARKET" => Some(Self::AfterMarket),
      "AFTER_HOURS" => Some(Self::AfterHours),
      "OVERNIGHT" => Some(Self::Overnight),
      "CLOSE" => Some(Self::Close),
      "CLOSED" => Some(Self::Closed),
      "CONTINUOUS" => Some(Self::Continuous),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(MarketSession, "a market session string");

/// Funding settlement classification emitted on `FundingRate` (`"REGULAR"`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum FundingType {
  /// Standard periodic perpetual funding settlement (`"REGULAR"`).
  Regular,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl FundingType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Regular => "REGULAR",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "REGULAR" => Some(Self::Regular),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(FundingType, "a funding type string");

/// Order execution lifecycle status (`"PENDING"`, `"OPEN"`, `"FILLED"`, `"REJECTED"`, `"CANCELLED"`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderStatus {
  /// Submitted to matching engine; awaiting transition (`"PENDING"`).
  Pending,
  /// Resting or partially filled on the book (`"OPEN"`).
  Open,
  /// Completely filled (`"FILLED"`).
  Filled,
  /// Rejected by gateway or matching engine (`"REJECTED"`).
  Rejected,
  /// Cancelled prior to full execution (`"CANCELLED"`).
  Cancelled,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Pending => "PENDING",
      Self::Open => "OPEN",
      Self::Filled => "FILLED",
      Self::Rejected => "REJECTED",
      Self::Cancelled => "CANCELLED",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "PENDING" => Some(Self::Pending),
      "OPEN" => Some(Self::Open),
      "FILLED" => Some(Self::Filled),
      "REJECTED" => Some(Self::Rejected),
      "CANCELLED" => Some(Self::Cancelled),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderStatus, "an order status string");

/// Matching-engine rejection or cancellation reason reported in `OrderState.reject_reason`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderRejectReason {
  /// No rejection or cancellation reason (`"UNSPECIFIED"`).
  Unspecified,
  /// Cancelled via single-order cancel API (`"CLIENT_CANCEL"`).
  ClientCancel,
  /// Cancelled via bulk cancel API (`"CLIENT_BULK_CANCEL"`).
  ClientBulkCancel,
  /// Cancelled by cancel-on-disconnect / session termination (`"CLIENT_SESSION_END"`).
  ClientSessionEnd,
  /// Cancelled by market halt or exchange action (`"MARKET_CANCEL"`).
  MarketCancel,
  /// Unfilled remainder cancelled due to IOC (`"IOC_CANCEL"`).
  IocCancel,
  /// Cancelled due to AON constraint (`"AON_CANCEL"`).
  AonCancel,
  /// Cancelled due to FOK constraint (`"FOK_CANCEL"`).
  FokCancel,
  /// Order expired past `signature.expiration` (`"EXPIRED"`).
  Expired,
  /// Post-only order would have taken liquidity (`"FAIL_POST_ONLY"`).
  FailPostOnly,
  /// Reduce-only order would have increased position (`"FAIL_REDUCE_ONLY"`).
  FailReduceOnly,
  /// Cancelled by market-maker protection (`"MM_PROTECTION"`).
  MmProtection,
  /// Prevented from matching against own order (`"SELF_TRADE_PROTECTION"`).
  SelfTradeProtection,
  /// Self-matched within the same sub-account (`"SELF_MATCHED_SUBACCOUNT"`).
  SelfMatchedSubaccount,
  /// Duplicate active `client_order_id` (`"OVERLAPPING_CLIENT_ORDER_ID"`).
  OverlappingClientOrderId,
  /// Insufficient margin (`"BELOW_MARGIN"`).
  BelowMargin,
  /// Cancelled due to account liquidation (`"LIQUIDATION"`).
  Liquidation,
  /// Rejected by risk management limits (`"RISK_MANAGEMENT"`).
  RiskManagement,
  /// EIP-712 signature verification failed (`"INVALID_SIGNATURE"`).
  InvalidSignature,
  /// Limit price outside permitted price bands (`"PRICE_OUT_OF_BOUNDS"`).
  PriceOutOfBounds,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderRejectReason {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unspecified => "UNSPECIFIED",
      Self::ClientCancel => "CLIENT_CANCEL",
      Self::ClientBulkCancel => "CLIENT_BULK_CANCEL",
      Self::ClientSessionEnd => "CLIENT_SESSION_END",
      Self::MarketCancel => "MARKET_CANCEL",
      Self::IocCancel => "IOC_CANCEL",
      Self::AonCancel => "AON_CANCEL",
      Self::FokCancel => "FOK_CANCEL",
      Self::Expired => "EXPIRED",
      Self::FailPostOnly => "FAIL_POST_ONLY",
      Self::FailReduceOnly => "FAIL_REDUCE_ONLY",
      Self::MmProtection => "MM_PROTECTION",
      Self::SelfTradeProtection => "SELF_TRADE_PROTECTION",
      Self::SelfMatchedSubaccount => "SELF_MATCHED_SUBACCOUNT",
      Self::OverlappingClientOrderId => "OVERLAPPING_CLIENT_ORDER_ID",
      Self::BelowMargin => "BELOW_MARGIN",
      Self::Liquidation => "LIQUIDATION",
      Self::RiskManagement => "RISK_MANAGEMENT",
      Self::InvalidSignature => "INVALID_SIGNATURE",
      Self::PriceOutOfBounds => "PRICE_OUT_OF_BOUNDS",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNSPECIFIED" => Some(Self::Unspecified),
      "CLIENT_CANCEL" => Some(Self::ClientCancel),
      "CLIENT_BULK_CANCEL" => Some(Self::ClientBulkCancel),
      "CLIENT_SESSION_END" => Some(Self::ClientSessionEnd),
      "MARKET_CANCEL" => Some(Self::MarketCancel),
      "IOC_CANCEL" => Some(Self::IocCancel),
      "AON_CANCEL" => Some(Self::AonCancel),
      "FOK_CANCEL" => Some(Self::FokCancel),
      "EXPIRED" => Some(Self::Expired),
      "FAIL_POST_ONLY" => Some(Self::FailPostOnly),
      "FAIL_REDUCE_ONLY" => Some(Self::FailReduceOnly),
      "MM_PROTECTION" => Some(Self::MmProtection),
      "SELF_TRADE_PROTECTION" => Some(Self::SelfTradeProtection),
      "SELF_MATCHED_SUBACCOUNT" => Some(Self::SelfMatchedSubaccount),
      "OVERLAPPING_CLIENT_ORDER_ID" => Some(Self::OverlappingClientOrderId),
      "BELOW_MARGIN" => Some(Self::BelowMargin),
      "LIQUIDATION" => Some(Self::Liquidation),
      "RISK_MANAGEMENT" => Some(Self::RiskManagement),
      "INVALID_SIGNATURE" => Some(Self::InvalidSignature),
      "PRICE_OUT_OF_BOUNDS" => Some(Self::PriceOutOfBounds),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderRejectReason, "an order reject reason string");

/// Classification of an internal, bridge, or vault transfer (`transfer_type`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum TransferType {
  /// Unspecified transfer type (`"UNSPECIFIED"`).
  Unspecified,
  /// Standard main/sub-account transfer (`"STANDARD"`).
  Standard,
  /// Fast Arbitrum bridge deposit (`"FAST_ARB_DEPOSIT"`).
  FastArbDeposit,
  /// Fast Arbitrum bridge withdrawal (`"FAST_ARB_WITHDRAWAL"`).
  FastArbWithdrawal,
  /// Non-native bridge deposit (`"NON_NATIVE_BRIDGE_DEPOSIT"`).
  NonNativeBridgeDeposit,
  /// Non-native bridge withdrawal (`"NON_NATIVE_BRIDGE_WITHDRAWAL"`).
  NonNativeBridgeWithdrawal,
  /// Vault investment transfer (`"VAULT_INVEST"`).
  VaultInvest,
  /// Vault redemption transfer (`"VAULT_REDEEM"`).
  VaultRedeem,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TransferType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unspecified => "UNSPECIFIED",
      Self::Standard => "STANDARD",
      Self::FastArbDeposit => "FAST_ARB_DEPOSIT",
      Self::FastArbWithdrawal => "FAST_ARB_WITHDRAWAL",
      Self::NonNativeBridgeDeposit => "NON_NATIVE_BRIDGE_DEPOSIT",
      Self::NonNativeBridgeWithdrawal => "NON_NATIVE_BRIDGE_WITHDRAWAL",
      Self::VaultInvest => "VAULT_INVEST",
      Self::VaultRedeem => "VAULT_REDEEM",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "UNSPECIFIED" => Some(Self::Unspecified),
      "STANDARD" => Some(Self::Standard),
      "FAST_ARB_DEPOSIT" => Some(Self::FastArbDeposit),
      "FAST_ARB_WITHDRAWAL" => Some(Self::FastArbWithdrawal),
      "NON_NATIVE_BRIDGE_DEPOSIT" => Some(Self::NonNativeBridgeDeposit),
      "NON_NATIVE_BRIDGE_WITHDRAWAL" => Some(Self::NonNativeBridgeWithdrawal),
      "VAULT_INVEST" => Some(Self::VaultInvest),
      "VAULT_REDEEM" => Some(Self::VaultRedeem),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(TransferType, "a transfer type string");

/// Margin accounting mode configured on a trading sub-account (`SubAccountSummary.margin_type`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum MarginType {
  /// Simple cross-margin (`"SIMPLE_CROSS_MARGIN"`).
  SimpleCrossMargin,
  /// Portfolio cross-margin (`"PORTFOLIO_CROSS_MARGIN"`).
  PortfolioCrossMargin,
  /// Isolated per-position margin (`"ISOLATED_MARGIN"`).
  IsolatedMargin,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl MarginType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::SimpleCrossMargin => "SIMPLE_CROSS_MARGIN",
      Self::PortfolioCrossMargin => "PORTFOLIO_CROSS_MARGIN",
      Self::IsolatedMargin => "ISOLATED_MARGIN",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "SIMPLE_CROSS_MARGIN" => Some(Self::SimpleCrossMargin),
      "PORTFOLIO_CROSS_MARGIN" => Some(Self::PortfolioCrossMargin),
      "ISOLATED_MARGIN" => Some(Self::IsolatedMargin),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(MarginType, "a margin type string");

/// Deposit settlement status on `DepositRecord`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum DepositStatus {
  /// Deposit detected and awaiting confirmation (`"PENDING"`).
  Pending,
  /// Deposit credited to funding account (`"COMPLETED"`).
  Completed,
  /// Deposit failed (`"FAILED"`).
  Failed,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl DepositStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Pending => "PENDING",
      Self::Completed => "COMPLETED",
      Self::Failed => "FAILED",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "PENDING" => Some(Self::Pending),
      "COMPLETED" => Some(Self::Completed),
      "FAILED" => Some(Self::Failed),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(DepositStatus, "a deposit status string");

/// Withdrawal settlement status on `WithdrawalRecord`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WithdrawalStatus {
  /// Withdrawal queued for L2/L1 settlement (`"PENDING"`).
  Pending,
  /// Withdrawal completed on-chain (`"COMPLETED"`).
  Completed,
  /// Withdrawal failed (`"FAILED"`).
  Failed,
  /// Withdrawal cancelled (`"CANCELLED"`).
  Cancelled,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl WithdrawalStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Pending => "PENDING",
      Self::Completed => "COMPLETED",
      Self::Failed => "FAILED",
      Self::Cancelled => "CANCELLED",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "PENDING" => Some(Self::Pending),
      "COMPLETED" => Some(Self::Completed),
      "FAILED" => Some(Self::Failed),
      "CANCELLED" => Some(Self::Cancelled),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(WithdrawalStatus, "a withdrawal status string");
