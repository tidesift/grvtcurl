//! Public Market Data REST models (`https://market-data.grvt.io/full/v1/*`) and opt-in `lite`
//! wire codecs.

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

pub use crate::error::{ApiError, PaginatedResult, ResultEnvelope};
use crate::{
  decimal::Decimal,
  enums::{
    AssetClass, DayOfWeek, FundingType, InstrumentStatus, Kind, KlineInterval, KlineType,
    MarketSession, SettlementPeriod, Venue,
  },
  ids::{CurrencyId, CurrencySymbol, Cursor, InstrumentHash, InstrumentName, TimestampNs, TradeId},
};

/// Request body for `POST /full/v1/all_instruments`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AllInstrumentsRequest {
  /// When `Some(true)`, returns only active instruments.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_active: Option<bool>,
}

/// Request body for `POST /full/v1/instruments`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct InstrumentsRequest {
  /// Filter by derivative instrument kinds.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  kind: Option<ThinVec<Kind>>,
  /// Filter by base currency symbols.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  base: Option<ThinVec<CurrencySymbol>>,
  /// Filter by quote currency symbols.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quote: Option<ThinVec<CurrencySymbol>>,
  /// Filter by active status.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_active: Option<bool>,
  /// Maximum number of instruments to return.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
}

/// Request body for `POST /full/v1/instrument`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct InstrumentRequest {
  /// Target instrument name (for example, `"BTC_USDT_Perp"`).
  instrument: InstrumentName,
}

/// Request body for `POST /full/v1/mini`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MiniTickerRequest {
  /// Target instrument name.
  instrument: InstrumentName,
}

/// Request body for `POST /full/v1/ticker`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TickerRequest {
  /// Target instrument name.
  instrument: InstrumentName,
}

/// Request body for `POST /full/v1/book`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderBookRequest {
  /// Target instrument name.
  instrument: InstrumentName,
  /// Maximum number of bid/ask levels per side (e.g., `10`, `50`, `100`, `500`).
  depth: u32,
}

/// Request body for `POST /full/v1/trade`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TradesRequest {
  /// Target instrument name.
  instrument: InstrumentName,
  /// Maximum number of recent trades to fetch.
  limit: u32,
}

/// Request body for `POST /full/v1/trade_history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TradeHistoryRequest {
  /// Target instrument name.
  instrument: InstrumentName,
  /// Inclusive lower bound in Unix nanoseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  start_time: Option<TimestampNs>,
  /// Inclusive upper bound in Unix nanoseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  end_time: Option<TimestampNs>,
  /// Maximum number of trades per page.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
  /// Continuation cursor returned by a previous page's `next` field.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cursor: Option<Cursor>,
}

/// Request body for `POST /full/v1/kline`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct KlineRequest {
  /// Target instrument name.
  instrument: InstrumentName,
  /// Candlestick bucket interval (`CI_1_M`..`CI_4_W`).
  interval: KlineInterval,
  /// Price series type (`TRADE`, `MARK`, `INDEX`, or `MID`; wire key `"type"`).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  kline_type: KlineType,
  /// Inclusive lower bound in Unix nanoseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  start_time: Option<TimestampNs>,
  /// Inclusive upper bound in Unix nanoseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  end_time: Option<TimestampNs>,
  /// Maximum number of candles per page.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
  /// Continuation cursor returned by a previous page's `next` field.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cursor: Option<Cursor>,
}

/// Request body for `POST /full/v1/funding`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingRateRequest {
  /// Target instrument name.
  instrument: InstrumentName,
  /// Inclusive lower bound in Unix nanoseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  start_time: Option<TimestampNs>,
  /// Inclusive upper bound in Unix nanoseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  end_time: Option<TimestampNs>,
  /// Maximum number of funding rows per page.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
  /// Continuation cursor returned by a previous page's `next` field.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cursor: Option<Cursor>,
  /// Optional aggregation mode string accepted by GRVT funding queries.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  agg_type: Option<Utf8Bytes>,
}

/// Supported currency registry entry returned by `POST /full/v1/currency`.
///
/// Supplies `id` (`u32`) and `balance_decimals` (e.g., `USDT`: `id = 3`, `balance_decimals = 6`)
/// required when signing EIP-712 `Transfer` and `Withdrawal` payloads.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Currency {
  /// Numeric currency identifier (`u32`, e.g., `3` for `USDT`, `256` for `GHYLD`).
  id: CurrencyId,
  /// Currency ticker symbol (for example, `"USDT"`).
  symbol: CurrencySymbol,
  /// Fixed-point balance decimals (for example, `6` for `USDT`).
  balance_decimals: u8,
  /// Integer scaling factor (`10^balance_decimals`; accepts string or integer on wire).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u64_str_or_num"))]
  quantity_multiplier: u64,
}

/// Full tradeable instrument specification returned by `POST /full/v1/all_instruments`,
/// `/full/v1/instruments`, and `/full/v1/instrument`.
///
/// Models all live mainnet/testnet fields across crypto, commodities, and RWA equities perps,
/// including `instrument_hash` and `base_decimals` required for EIP-712 order signing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Instrument {
  /// Readable instrument symbol (for example, `"BTC_USDT_Perp"`).
  instrument: InstrumentName,
  /// `0x`-prefixed hex asset ID used as EIP-712 `OrderLeg.assetID` (for example, `"0x030501"`).
  instrument_hash: InstrumentHash,
  /// Base asset currency symbol.
  base: CurrencySymbol,
  /// Quote / settlement currency symbol.
  quote: CurrencySymbol,
  /// Instrument kind (`PERPETUAL`, `FUTURE`, `CALL`, `PUT`, `SPOT_SWAP`, `STABLE_PERP`).
  kind: Kind,
  /// Supported execution venues (`ORDERBOOK`, `RFQ`).
  #[view(get(const = false))]
  venues: ThinVec<Venue>,
  /// Expiry or funding settlement schedule (absent for `SPOT_SWAP` instruments).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  settlement_period: Option<SettlementPeriod>,
  /// Base quantity exponent (`contractSize = floor(size * 10^base_decimals)`; may be negative).
  base_decimals: i32,
  /// Quote currency decimal precision.
  quote_decimals: i32,
  /// Minimum price tick increment.
  tick_size: Decimal,
  /// Minimum order size in base units.
  min_size: Decimal,
  /// Listing creation timestamp in Unix nanoseconds.
  create_time: TimestampNs,
  /// Maximum allowed position size in base units (absent for `SPOT_SWAP` instruments).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_position_size: Option<Decimal>,
  /// Funding settlement cadence in hours (for example, `8`, `4`, `24`, or `1`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_interval_hours: Option<u32>,
  /// Upper cap applied to funding rates over `funding_interval_hours`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  adjusted_funding_rate_cap: Option<Decimal>,
  /// Lower floor applied to funding rates over `funding_interval_hours`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  adjusted_funding_rate_floor: Option<Decimal>,
  /// Minimum order notional value in quote currency units.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  min_notional: Option<Decimal>,
  /// Underlying asset class (`CRYPTO`, `COMMODITY`, `EQUITY`, `COMMODITY_CME`, `EQUITY_NASDAQ`,
  /// etc.).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  asset_class: Option<AssetClass>,
  /// Current instrument trading lifecycle status.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status: Option<InstrumentStatus>,
  /// Optional market session indicator for RWA / non-24/7 instruments.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  session: Option<MarketSession>,
  /// Guaranteed exit band expressed in percentage points (`STABLE_PERP`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  guaranteed_exit_band: Option<Decimal>,
  /// Spread penalty tolerance expressed in percentage points (`STABLE_PERP`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spread_penalty_tolerance: Option<Decimal>,
  /// Unix nanosecond timestamp at which a scheduled funding cap adjustment takes effect.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_cap_adjustment_time: Option<TimestampNs>,
  /// Scheduled daily funding cap adjustment value.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_cap_adjustment_value: Option<Decimal>,
  /// Weekday whose daily funding charge covers three weekend days (`STABLE_PERP`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  triple_swap_day: Option<DayOfWeek>,
}

/// Lightweight BBO + mark/index/last/mid ticker returned by `POST /full/v1/mini` and WebSocket
/// `v1.mini.s` / `v1.mini.d`.
///
/// Delta frames (`v1.mini.d`) may omit unchanged fields, so price and size fields are optional.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MiniTicker {
  /// Event emission timestamp in Unix nanoseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  event_time: Option<TimestampNs>,
  /// Instrument symbol.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  instrument: Option<InstrumentName>,
  /// Current mark price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  mark_price: Option<Decimal>,
  /// Current oracle index price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  index_price: Option<Decimal>,
  /// Most recent executed trade price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  last_price: Option<Decimal>,
  /// Most recent executed trade size.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  last_size: Option<Decimal>,
  /// Current mid-book price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  mid_price: Option<Decimal>,
  /// Current best bid price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  best_bid_price: Option<Decimal>,
  /// Available base quantity at `best_bid_price`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  best_bid_size: Option<Decimal>,
  /// Current best ask price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  best_ask_price: Option<Decimal>,
  /// Available base quantity at `best_ask_price`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  best_ask_size: Option<Decimal>,
}

/// Full 28-field market ticker returned by `POST /full/v1/ticker` and WebSocket `v1.ticker.s` /
/// `v1.ticker.d`.
///
/// Note: on `Ticker` the deprecated 8-hour funding fields use `funding_rate_8h_curr` and
/// `funding_rate_8h_avg` (no underscore between `8` and `h`), whereas [`FundingRate`] uses
/// `funding_rate_8_h_avg` on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Ticker {
  /// Event emission timestamp in Unix nanoseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  event_time: Option<TimestampNs>,
  /// Instrument symbol.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  instrument: Option<InstrumentName>,
  /// Current mark price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  mark_price: Option<Decimal>,
  /// Current oracle index price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  index_price: Option<Decimal>,
  /// Most recent executed trade price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  last_price: Option<Decimal>,
  /// Most recent executed trade size.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  last_size: Option<Decimal>,
  /// Current mid-book price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  mid_price: Option<Decimal>,
  /// Current best bid price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  best_bid_price: Option<Decimal>,
  /// Available base quantity at `best_bid_price`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  best_bid_size: Option<Decimal>,
  /// Current best ask price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  best_ask_price: Option<Decimal>,
  /// Available base quantity at `best_ask_price`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  best_ask_size: Option<Decimal>,
  /// Current 8-hour funding rate (deprecated wire key `funding_rate_8h_curr`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_rate_8h_curr: Option<Decimal>,
  /// Average 8-hour funding rate (deprecated wire key `funding_rate_8h_avg`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_rate_8h_avg: Option<Decimal>,
  /// Implied interest rate component.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  interest_rate: Option<Decimal>,
  /// Forward price (for dated futures/options).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  forward_price: Option<Decimal>,
  /// 24-hour taker buy volume in base asset units.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  buy_volume_24h_b: Option<Decimal>,
  /// 24-hour taker sell volume in base asset units.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  sell_volume_24h_b: Option<Decimal>,
  /// 24-hour taker buy volume in quote asset units.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  buy_volume_24h_q: Option<Decimal>,
  /// 24-hour taker sell volume in quote asset units.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  sell_volume_24h_q: Option<Decimal>,
  /// 24-hour highest traded price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  high_price: Option<Decimal>,
  /// 24-hour lowest traded price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  low_price: Option<Decimal>,
  /// 24-hour opening trade price.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  open_price: Option<Decimal>,
  /// Current open interest in base asset units.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  open_interest: Option<Decimal>,
  /// Ratio of net long vs. net short accounts on the instrument.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  long_short_ratio: Option<Decimal>,
  /// Active funding rate over `funding_interval_hours`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_rate: Option<Decimal>,
  /// Funding settlement cadence in hours.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_interval_hours: Option<u32>,
  /// Next funding settlement timestamp in Unix nanoseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  next_funding_time: Option<TimestampNs>,
  /// Current instrument status.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status: Option<InstrumentStatus>,
  /// Current market trading session (for example, `"REGULAR"` or `"CLOSE"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  session: Option<MarketSession>,
  /// Long open interest in base asset units (excluding qualified makers and DMMs).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  long_open_interest: Option<Decimal>,
  /// Short open interest in base asset units (excluding qualified makers and DMMs).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  short_open_interest: Option<Decimal>,
  /// Indicative annualized funding rate in percent for retail longs (`STABLE_PERP`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_rate_long_apr_pct: Option<Decimal>,
  /// Indicative annualized funding rate in percent for retail shorts (`STABLE_PERP`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_rate_short_apr_pct: Option<Decimal>,
}

/// Single L2 price level inside [`OrderBook`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BookLevel {
  /// Price of this level.
  price: Decimal,
  /// Aggregate resting quantity at `price` (`"0"` on deltas removes the level).
  size: Decimal,
  /// Number of individual resting orders aggregated at `price`.
  num_orders: u32,
}

/// L2 order book snapshot or delta returned by `POST /full/v1/book` and WebSocket `v1.book.s` /
/// `v1.book.d`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderBook {
  /// Event timestamp in Unix nanoseconds.
  event_time: TimestampNs,
  /// Instrument symbol.
  instrument: InstrumentName,
  /// Bid levels ordered descending by price.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  bids: ThinVec<BookLevel>,
  /// Ask levels ordered ascending by price.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  asks: ThinVec<BookLevel>,
}

/// Public executed trade returned by `POST /full/v1/trade`, `POST /full/v1/trade_history`, and
/// WebSocket `v1.trade`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PublicTrade {
  /// Execution timestamp in Unix nanoseconds.
  event_time: TimestampNs,
  /// Instrument symbol.
  instrument: InstrumentName,
  /// `true` if the aggressor (taker) bought the base asset.
  is_taker_buyer: bool,
  /// Executed base quantity.
  size: Decimal,
  /// Execution price.
  price: Decimal,
  /// Mark price at execution time.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  mark_price: Option<Decimal>,
  /// Index price at execution time.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  index_price: Option<Decimal>,
  /// Implied interest rate at execution time.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  interest_rate: Option<Decimal>,
  /// Forward price at execution time.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  forward_price: Option<Decimal>,
  /// Exchange trade identifier (live format is hyphenated, e.g., `"236249667-1"`).
  trade_id: TradeId,
  /// Execution venue (`ORDERBOOK` or `RFQ`).
  venue: Venue,
  /// Whether this trade matched against a Retail Price Improvement (RPI) order.
  #[cfg_attr(feature = "serde", serde(default))]
  is_rpi: bool,
}

/// OHLCV candlestick bar returned by `POST /full/v1/kline` and WebSocket `v1.candle`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Kline {
  /// Bar open timestamp in Unix nanoseconds.
  open_time: TimestampNs,
  /// Bar close timestamp in Unix nanoseconds.
  close_time: TimestampNs,
  /// Opening price.
  open: Decimal,
  /// Closing price.
  close: Decimal,
  /// Highest price during the interval.
  high: Decimal,
  /// Lowest price during the interval.
  low: Decimal,
  /// Volume traded in base asset units (`volume_b`).
  volume_b: Decimal,
  /// Volume traded in quote asset units (`volume_q`).
  volume_q: Decimal,
  /// Number of trades executed during the interval.
  trades: u64,
  /// Instrument symbol.
  instrument: InstrumentName,
}

/// Historical funding rate row returned by `POST /full/v1/funding`.
///
/// **Live wire quirks:**
/// - The deprecated 8-hour average field is named `funding_rate_8_h_avg` (with an underscore
///   between `8` and `h`), unlike [`Ticker::funding_rate_8h_avg`].
/// - `STABLE_PERP` instruments omit `funding_rate` and `funding_rate_8_h_avg` and instead emit
///   `funding_rate_long_apr_pct`, `funding_rate_short_apr_pct`, and `funding_multiplier`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingRate {
  /// Instrument symbol.
  instrument: InstrumentName,
  /// Settled funding rate for the interval (absent on `STABLE_PERP` instruments).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_rate: Option<Decimal>,
  /// Funding settlement timestamp in Unix nanoseconds.
  funding_time: TimestampNs,
  /// Mark price recorded at funding settlement (index price for `STABLE_PERP`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  mark_price: Option<Decimal>,
  /// Deprecated 8-hour average funding rate (wire key `"funding_rate_8_h_avg"`).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "funding_rate_8_h_avg",
      default,
      skip_serializing_if = "Option::is_none"
    )
  )]
  funding_rate_8h_avg: Option<Decimal>,
  /// Funding settlement cadence in hours.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_interval_hours: Option<u32>,
  /// Annualized funding rate in percent for retail longs (`STABLE_PERP`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_rate_long_apr_pct: Option<Decimal>,
  /// Annualized funding rate in percent for retail shorts (`STABLE_PERP`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_rate_short_apr_pct: Option<Decimal>,
  /// Number of funding days covered by this charge (`3` on triple-swap day, `1` otherwise;
  /// `STABLE_PERP`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_multiplier: Option<u32>,
  /// Funding settlement classification (for example, `"REGULAR"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_type: Option<FundingType>,
}

/// Opt-in `/lite/v1` compact wire models (`et`, `i`, `bb`, `bb1`, `ba`, `ba1`, ...) converting
/// losslessly into canonical `full/v1` types.
pub mod lite {
  use packvec::ThinVec;
  #[cfg(feature = "serde")]
  use serde::{Deserialize, Serialize};
  use vitrina::View;

  #[cfg(target_has_atomic = "ptr")]
  use super::OrderBook;
  use super::{BookLevel, MiniTicker, Ticker};
  use crate::{
    decimal::Decimal,
    enums::{InstrumentStatus, MarketSession},
    ids::{Cursor, InstrumentName, TimestampNs},
  };

  /// Compact `/lite/v1` single-result envelope (`{"r": T}`).
  #[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
  #[view(get(const, attrs(inline)))]
  #[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  pub struct LiteResultEnvelope<T> {
    /// Unwrapped endpoint payload (wire key `"r"`).
    #[view(get(by = ref))]
    #[cfg_attr(feature = "serde", serde(rename = "r"))]
    result: T,
  }

  impl<T> LiteResultEnvelope<T> {
    /// Consumes the envelope and returns the inner payload.
    #[inline]
    pub fn into_result(self) -> T {
      self.result
    }
  }

  /// Compact `/lite/v1` paginated envelope (`{"r": T, "n"?: "<cursor>"}`).
  #[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
  #[view(get(const, attrs(inline)))]
  #[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
  #[cfg_attr(feature = "serde", serde(bound(deserialize = "T: Deserialize<'de>")))]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  pub struct LitePaginatedResult<T> {
    /// Page payload (wire key `"r"`).
    #[view(get(by = ref))]
    #[cfg_attr(feature = "serde", serde(rename = "r"))]
    result: T,
    /// Continuation cursor (wire key `"n"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "n", default, skip_serializing_if = "Option::is_none")
    )]
    next: Option<Cursor>,
  }

  impl<T> LitePaginatedResult<T> {
    /// Consumes the envelope and returns `(result, next)`.
    #[inline]
    pub fn into_parts(self) -> (T, Option<Cursor>) {
      (self.result, self.next)
    }
  }

  /// Compact `/lite/v1/mini` wire model convertible into [`MiniTicker`].
  #[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
  #[view(get(const, attrs(inline)))]
  #[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  pub struct LiteMiniTicker {
    /// Event timestamp in Unix nanoseconds (wire key `"et"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "et", default, skip_serializing_if = "Option::is_none")
    )]
    event_time: Option<TimestampNs>,
    /// Instrument symbol (wire key `"i"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "i", default, skip_serializing_if = "Option::is_none")
    )]
    instrument: Option<InstrumentName>,
    /// Mark price (wire key `"mp"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "mp", default, skip_serializing_if = "Option::is_none")
    )]
    mark_price: Option<Decimal>,
    /// Index price (wire key `"ip"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "ip", default, skip_serializing_if = "Option::is_none")
    )]
    index_price: Option<Decimal>,
    /// Last price (wire key `"lp"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "lp", default, skip_serializing_if = "Option::is_none")
    )]
    last_price: Option<Decimal>,
    /// Last trade size (wire key `"ls"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "ls", default, skip_serializing_if = "Option::is_none")
    )]
    last_size: Option<Decimal>,
    /// Mid price (wire key `"mp1"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "mp1", default, skip_serializing_if = "Option::is_none")
    )]
    mid_price: Option<Decimal>,
    /// Best bid price (wire key `"bb"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "bb", default, skip_serializing_if = "Option::is_none")
    )]
    best_bid_price: Option<Decimal>,
    /// Best bid size (wire key `"bb1"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "bb1", default, skip_serializing_if = "Option::is_none")
    )]
    best_bid_size: Option<Decimal>,
    /// Best ask price (wire key `"ba"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "ba", default, skip_serializing_if = "Option::is_none")
    )]
    best_ask_price: Option<Decimal>,
    /// Best ask size (wire key `"ba1"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "ba1", default, skip_serializing_if = "Option::is_none")
    )]
    best_ask_size: Option<Decimal>,
  }

  impl LiteMiniTicker {
    /// Converts this compact lite payload into a canonical [`MiniTicker`].
    #[inline]
    pub fn into_full(self) -> MiniTicker {
      MiniTicker {
        event_time: self.event_time,
        instrument: self.instrument,
        mark_price: self.mark_price,
        index_price: self.index_price,
        last_price: self.last_price,
        last_size: self.last_size,
        mid_price: self.mid_price,
        best_bid_price: self.best_bid_price,
        best_bid_size: self.best_bid_size,
        best_ask_price: self.best_ask_price,
        best_ask_size: self.best_ask_size,
      }
    }
  }

  impl From<LiteMiniTicker> for MiniTicker {
    #[inline]
    fn from(lite: LiteMiniTicker) -> Self {
      lite.into_full()
    }
  }

  /// Compact `/lite/v1/ticker` wire model convertible into [`Ticker`].
  #[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
  #[view(get(const, attrs(inline)))]
  #[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  pub struct LiteTicker {
    /// Event timestamp in Unix nanoseconds (wire key `"et"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "et", default, skip_serializing_if = "Option::is_none")
    )]
    event_time: Option<TimestampNs>,
    /// Instrument symbol (wire key `"i"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "i", default, skip_serializing_if = "Option::is_none")
    )]
    instrument: Option<InstrumentName>,
    /// Mark price (wire key `"mp"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "mp", default, skip_serializing_if = "Option::is_none")
    )]
    mark_price: Option<Decimal>,
    /// Index price (wire key `"ip"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "ip", default, skip_serializing_if = "Option::is_none")
    )]
    index_price: Option<Decimal>,
    /// Last price (wire key `"lp"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "lp", default, skip_serializing_if = "Option::is_none")
    )]
    last_price: Option<Decimal>,
    /// Last trade size (wire key `"ls"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "ls", default, skip_serializing_if = "Option::is_none")
    )]
    last_size: Option<Decimal>,
    /// Mid price (wire key `"mp1"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "mp1", default, skip_serializing_if = "Option::is_none")
    )]
    mid_price: Option<Decimal>,
    /// Best bid price (wire key `"bb"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "bb", default, skip_serializing_if = "Option::is_none")
    )]
    best_bid_price: Option<Decimal>,
    /// Best bid size (wire key `"bb1"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "bb1", default, skip_serializing_if = "Option::is_none")
    )]
    best_bid_size: Option<Decimal>,
    /// Best ask price (wire key `"ba"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "ba", default, skip_serializing_if = "Option::is_none")
    )]
    best_ask_price: Option<Decimal>,
    /// Best ask size (wire key `"ba1"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "ba1", default, skip_serializing_if = "Option::is_none")
    )]
    best_ask_size: Option<Decimal>,
    /// Deprecated 8-hour current funding rate (wire key `"fr"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "fr", default, skip_serializing_if = "Option::is_none")
    )]
    funding_rate_8h_curr: Option<Decimal>,
    /// Deprecated 8-hour average funding rate (wire key `"fr1"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "fr1", default, skip_serializing_if = "Option::is_none")
    )]
    funding_rate_8h_avg: Option<Decimal>,
    /// Interest rate (wire key `"ir"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "ir", default, skip_serializing_if = "Option::is_none")
    )]
    interest_rate: Option<Decimal>,
    /// Forward price (wire key `"fp"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "fp", default, skip_serializing_if = "Option::is_none")
    )]
    forward_price: Option<Decimal>,
    /// 24-hour buy volume in base units (wire key `"bv"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "bv", default, skip_serializing_if = "Option::is_none")
    )]
    buy_volume_24h_b: Option<Decimal>,
    /// 24-hour sell volume in base units (wire key `"sv"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "sv", default, skip_serializing_if = "Option::is_none")
    )]
    sell_volume_24h_b: Option<Decimal>,
    /// 24-hour buy volume in quote units (wire key `"bv1"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "bv1", default, skip_serializing_if = "Option::is_none")
    )]
    buy_volume_24h_q: Option<Decimal>,
    /// 24-hour sell volume in quote units (wire key `"sv1"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "sv1", default, skip_serializing_if = "Option::is_none")
    )]
    sell_volume_24h_q: Option<Decimal>,
    /// 24-hour high price (wire key `"hp"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "hp", default, skip_serializing_if = "Option::is_none")
    )]
    high_price: Option<Decimal>,
    /// 24-hour low price (wire key `"lp1"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "lp1", default, skip_serializing_if = "Option::is_none")
    )]
    low_price: Option<Decimal>,
    /// 24-hour open price (wire key `"op"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "op", default, skip_serializing_if = "Option::is_none")
    )]
    open_price: Option<Decimal>,
    /// Open interest in base units (wire key `"oi"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "oi", default, skip_serializing_if = "Option::is_none")
    )]
    open_interest: Option<Decimal>,
    /// Long/short account ratio (wire key `"ls1"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "ls1", default, skip_serializing_if = "Option::is_none")
    )]
    long_short_ratio: Option<Decimal>,
    /// Active funding rate (wire key `"fr2"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "fr2", default, skip_serializing_if = "Option::is_none")
    )]
    funding_rate: Option<Decimal>,
    /// Funding interval hours (wire key `"fi"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "fi", default, skip_serializing_if = "Option::is_none")
    )]
    funding_interval_hours: Option<u32>,
    /// Next funding timestamp in Unix nanoseconds (wire key `"nf"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "nf", default, skip_serializing_if = "Option::is_none")
    )]
    next_funding_time: Option<TimestampNs>,
    /// Instrument status (wire key `"s"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "s", default, skip_serializing_if = "Option::is_none")
    )]
    status: Option<InstrumentStatus>,
    /// Market session (wire key `"s1"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "s1", default, skip_serializing_if = "Option::is_none")
    )]
    session: Option<MarketSession>,
    /// Long open interest in base units (wire key `"lo"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "lo", default, skip_serializing_if = "Option::is_none")
    )]
    long_open_interest: Option<Decimal>,
    /// Short open interest in base units (wire key `"so"`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "so", default, skip_serializing_if = "Option::is_none")
    )]
    short_open_interest: Option<Decimal>,
    /// Annualized retail long funding APR percentage (wire key `"fr3"`, `STABLE_PERP`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "fr3", default, skip_serializing_if = "Option::is_none")
    )]
    funding_rate_long_apr_pct: Option<Decimal>,
    /// Annualized retail short funding APR percentage (wire key `"fr4"`, `STABLE_PERP`).
    #[cfg_attr(
      feature = "serde",
      serde(rename = "fr4", default, skip_serializing_if = "Option::is_none")
    )]
    funding_rate_short_apr_pct: Option<Decimal>,
  }

  impl LiteTicker {
    /// Converts this compact lite payload into a canonical [`Ticker`].
    #[inline]
    pub fn into_full(self) -> Ticker {
      Ticker {
        event_time: self.event_time,
        instrument: self.instrument,
        mark_price: self.mark_price,
        index_price: self.index_price,
        last_price: self.last_price,
        last_size: self.last_size,
        mid_price: self.mid_price,
        best_bid_price: self.best_bid_price,
        best_bid_size: self.best_bid_size,
        best_ask_price: self.best_ask_price,
        best_ask_size: self.best_ask_size,
        funding_rate_8h_curr: self.funding_rate_8h_curr,
        funding_rate_8h_avg: self.funding_rate_8h_avg,
        interest_rate: self.interest_rate,
        forward_price: self.forward_price,
        buy_volume_24h_b: self.buy_volume_24h_b,
        sell_volume_24h_b: self.sell_volume_24h_b,
        buy_volume_24h_q: self.buy_volume_24h_q,
        sell_volume_24h_q: self.sell_volume_24h_q,
        high_price: self.high_price,
        low_price: self.low_price,
        open_price: self.open_price,
        open_interest: self.open_interest,
        long_short_ratio: self.long_short_ratio,
        funding_rate: self.funding_rate,
        funding_interval_hours: self.funding_interval_hours,
        next_funding_time: self.next_funding_time,
        status: self.status,
        session: self.session,
        long_open_interest: self.long_open_interest,
        short_open_interest: self.short_open_interest,
        funding_rate_long_apr_pct: self.funding_rate_long_apr_pct,
        funding_rate_short_apr_pct: self.funding_rate_short_apr_pct,
      }
    }
  }

  impl From<LiteTicker> for Ticker {
    #[inline]
    fn from(lite: LiteTicker) -> Self {
      lite.into_full()
    }
  }

  /// Compact `/lite/v1/book` price level (`{"p", "s", "no"}`).
  #[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
  #[view(new(const, attrs(inline)), get(const, attrs(inline)))]
  #[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  pub struct LiteBookLevel {
    /// Level price (wire key `"p"`).
    #[cfg_attr(feature = "serde", serde(rename = "p"))]
    price: Decimal,
    /// Aggregate level size (wire key `"s"`).
    #[cfg_attr(feature = "serde", serde(rename = "s"))]
    size: Decimal,
    /// Number of resting orders (wire key `"no"`).
    #[cfg_attr(feature = "serde", serde(rename = "no"))]
    num_orders: u32,
  }

  impl LiteBookLevel {
    /// Converts this lite level into a canonical [`BookLevel`].
    #[inline]
    pub const fn into_full(self) -> BookLevel {
      BookLevel::new(self.price, self.size, self.num_orders)
    }
  }

  impl From<LiteBookLevel> for BookLevel {
    #[inline]
    fn from(level: LiteBookLevel) -> Self {
      level.into_full()
    }
  }

  /// Compact `/lite/v1/book` snapshot/delta (`{"et", "i", "b", "a"}`).
  #[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
  #[view(get(const, attrs(inline)))]
  #[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  pub struct LiteOrderBook {
    /// Event timestamp in Unix nanoseconds (wire key `"et"`).
    #[cfg_attr(feature = "serde", serde(rename = "et"))]
    event_time: TimestampNs,
    /// Instrument symbol (wire key `"i"`).
    #[cfg_attr(feature = "serde", serde(rename = "i"))]
    instrument: InstrumentName,
    /// Bid levels (wire key `"b"`).
    #[view(get(const = false))]
    #[cfg_attr(feature = "serde", serde(rename = "b", default))]
    bids: ThinVec<LiteBookLevel>,
    /// Ask levels (wire key `"a"`).
    #[view(get(const = false))]
    #[cfg_attr(feature = "serde", serde(rename = "a", default))]
    asks: ThinVec<LiteBookLevel>,
  }

  #[cfg(target_has_atomic = "ptr")]
  #[cfg_attr(docsrs, doc(cfg(target_has_atomic = "ptr")))]
  impl LiteOrderBook {
    /// Converts this compact lite order book into a canonical [`OrderBook`].
    #[inline]
    pub fn into_full(self) -> OrderBook {
      OrderBook {
        event_time: self.event_time,
        instrument: self.instrument,
        bids: self
          .bids
          .iter()
          .copied()
          .map(LiteBookLevel::into_full)
          .collect(),
        asks: self
          .asks
          .iter()
          .copied()
          .map(LiteBookLevel::into_full)
          .collect(),
      }
    }
  }

  #[cfg(target_has_atomic = "ptr")]
  #[cfg_attr(docsrs, doc(cfg(target_has_atomic = "ptr")))]
  impl From<LiteOrderBook> for OrderBook {
    #[inline]
    fn from(book: LiteOrderBook) -> Self {
      book.into_full()
    }
  }
}
