//! Positions, trade fills, funding payments, sub-account / funding / aggregated account
//! summaries, and risk / leverage configuration models (`https://trades.grvt.io/full/v1/*`).

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{Kind, MarginType, Venue},
  ids::{
    AccountId, ClientOrderId, CurrencySymbol, Cursor, EvmAddress, InstrumentName, OrderId,
    SubAccountId, TimestampNs, TradeId, VaultId,
  },
};

/// Request body for `POST /full/v1/positions`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PositionsRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Optional instrument kind filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  kind: Option<ThinVec<Kind>>,
  /// Optional base currency filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  base: Option<ThinVec<CurrencySymbol>>,
  /// Optional quote currency filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quote: Option<ThinVec<CurrencySymbol>>,
}

/// Active perpetual or futures position returned by `POST /full/v1/positions`,
/// [`SubAccountSummary`], and WebSocket `v1.position`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Position {
  /// Snapshot or update timestamp in Unix nanoseconds.
  event_time: TimestampNs,
  /// Owning trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Instrument symbol.
  instrument: InstrumentName,
  /// Signed position size in base units (positive for long, negative for short).
  size: Decimal,
  /// Position notional value in quote currency units.
  notional: Decimal,
  /// Volume-weighted average entry price.
  entry_price: Decimal,
  /// Average exit price, if partially or fully closed.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  exit_price: Option<Decimal>,
  /// Current mark price used for unrealized PnL and margining.
  mark_price: Decimal,
  /// Unrealized PnL in quote currency units.
  unrealized_pnl: Decimal,
  /// Realized PnL in quote currency units.
  realized_pnl: Decimal,
  /// Combined realized + unrealized PnL.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  total_pnl: Option<Decimal>,
  /// Return on investment ratio.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  roi: Option<Decimal>,
  /// Quote asset index price in USD.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quote_index_price: Option<Decimal>,
  /// Estimated liquidation price under current account margin.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  est_liquidation_price: Option<Decimal>,
  /// Configured initial leverage on this instrument.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  leverage: Option<Decimal>,
}

/// Request body for `POST /full/v1/fill_history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FillHistoryRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Optional instrument kind filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  kind: Option<ThinVec<Kind>>,
  /// Optional base currency filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  base: Option<ThinVec<CurrencySymbol>>,
  /// Optional quote currency filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quote: Option<ThinVec<CurrencySymbol>>,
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
  /// Maximum number of fills per page.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
  /// Continuation cursor returned by a previous page.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cursor: Option<Cursor>,
}

/// Private trade fill execution returned by `POST /full/v1/fill_history` and WebSocket `v1.fill`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Fill {
  /// Execution timestamp in Unix nanoseconds.
  event_time: TimestampNs,
  /// Executing trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Instrument symbol.
  instrument: InstrumentName,
  /// `true` if this sub-account bought the base asset.
  is_buyer: bool,
  /// `true` if this sub-account took liquidity (`false` for maker).
  is_taker: bool,
  /// Executed base quantity.
  size: Decimal,
  /// Fill execution price.
  price: Decimal,
  /// Mark price at fill time.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  mark_price: Option<Decimal>,
  /// Index price at fill time.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  index_price: Option<Decimal>,
  /// Implied interest rate at fill time.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  interest_rate: Option<Decimal>,
  /// Forward price at fill time.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  forward_price: Option<Decimal>,
  /// Realized PnL attributed to this fill.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  realized_pnl: Option<Decimal>,
  /// Trading fee charged (negative indicates a maker rebate).
  fee: Decimal,
  /// Effective fee rate applied to this fill.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee_rate: Option<Decimal>,
  /// Exchange trade identifier (e.g., `"236249667-1"`).
  trade_id: TradeId,
  /// Backend-assigned order identifier.
  order_id: OrderId,
  /// Execution venue (`ORDERBOOK` or `RFQ`).
  venue: Venue,
  /// Whether this fill resulted from a liquidation.
  #[cfg_attr(feature = "serde", serde(default))]
  is_liquidation: bool,
  /// Echoed client-assigned order identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Signer EVM address that authorized the order.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  signer: Option<EvmAddress>,
  /// Optional broker identifier attached to the order.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  broker: Option<Utf8Bytes>,
  /// Whether this fill executed as Retail Price Improvement (RPI).
  #[cfg_attr(feature = "serde", serde(default))]
  is_rpi: bool,
  /// Builder EVM address, if this fill came from an `OrderWithBuilderFee`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder: Option<EvmAddress>,
  /// Builder fee rate fraction applied to this fill.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_fee_rate: Option<Decimal>,
  /// Builder fee amount paid on this fill.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_fee: Option<Decimal>,
}

/// Request body for `POST /full/v1/funding_payment_history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingPaymentHistoryRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Optional target instrument filter.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  instrument: Option<InstrumentName>,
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
  /// Maximum number of funding payment rows per page.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
  /// Continuation cursor returned by a previous page.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cursor: Option<Cursor>,
}

/// Perpetual funding payment row returned by `POST /full/v1/funding_payment_history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingPayment {
  /// Funding settlement timestamp in Unix nanoseconds.
  event_time: TimestampNs,
  /// Trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Instrument symbol.
  instrument: InstrumentName,
  /// Settlement currency symbol (for example, `"USDT"`).
  currency: CurrencySymbol,
  /// Signed funding payment amount (negative means paid; positive means received).
  amount: Decimal,
  /// Optional ledger transaction identifier.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tx_id: Option<Utf8Bytes>,
}

/// Spot asset balance held in a sub-account or funding account.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotBalance {
  /// Asset currency symbol.
  currency: CurrencySymbol,
  /// Spot balance in currency units.
  balance: Decimal,
  /// Oracle index price of `currency` in USD.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  index_price: Option<Decimal>,
}

/// Vault investment entry nested inside [`FundingAccountSummary`] and
/// [`AggregatedAccountSummary`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultInvestment {
  /// Target vault identifier.
  vault_id: VaultId,
  /// Number of LP share tokens held.
  num_lp_tokens: Decimal,
  /// Current LP share price.
  share_price: Decimal,
  /// USD notional value invested.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  usd_notional_invested: Option<Decimal>,
}

/// Request body for `POST /full/v1/account_summary`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubAccountSummaryRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
}

/// Request body for `POST /full/v1/account_history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubAccountHistoryRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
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
  /// Maximum number of snapshots per page.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
  /// Continuation cursor returned by a previous page.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cursor: Option<Cursor>,
}

/// Trading sub-account margin, equity, spot balance, and position snapshot returned by
/// `POST /full/v1/account_summary` and `POST /full/v1/account_history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubAccountSummary {
  /// Snapshot timestamp in Unix nanoseconds.
  event_time: TimestampNs,
  /// Trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Configured margin accounting mode.
  margin_type: MarginType,
  /// Settlement / accounting currency symbol (for example, `"USDT"`).
  settle_currency: CurrencySymbol,
  /// Aggregate unrealized PnL across open positions.
  unrealized_pnl: Decimal,
  /// Total sub-account equity denominated in `settle_currency`.
  total_equity: Decimal,
  /// Initial margin required to support active positions and open orders.
  initial_margin: Decimal,
  /// Maintenance margin required to avoid liquidation.
  maintenance_margin: Decimal,
  /// Maintenance margin requirement ratio, if emitted.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  maintenance_margin_requirement_rate: Option<Decimal>,
  /// Equity available to transfer out or allocate to new orders.
  available_balance: Decimal,
  /// Spot collateral balances held in this sub-account.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  spot_balances: ThinVec<SpotBalance>,
  /// Open derivative positions held in this sub-account.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  positions: ThinVec<Position>,
  /// Oracle index price of `settle_currency` in USD.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  settle_index_price: Option<Decimal>,
  /// De-risk margin threshold.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  derisk_margin: Option<Decimal>,
  /// Ratio of de-risk margin to maintenance margin.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  derisk_to_maintenance_margin_ratio: Option<Decimal>,
  /// Total cross-margin equity (multi-asset / isolated-hybrid accounts).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  total_cross_equity: Option<Decimal>,
  /// Unrealized PnL across cross-margined positions.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cross_unrealized_pnl: Option<Decimal>,
}

/// Main funding account summary returned by `POST /full/v1/funding_account_summary`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingAccountSummary {
  /// Main funding account identifier.
  main_account_id: AccountId,
  /// Total equity held directly in the funding account (denominated in USD).
  total_equity: Decimal,
  /// Spot asset balances held in the funding account.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  spot_balances: ThinVec<SpotBalance>,
  /// Active vault LP investments owned by this funding account.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  vault_investments: ThinVec<VaultInvestment>,
}

/// Portfolio-wide summary across the main funding account and all trading sub-accounts, returned
/// by `POST /full/v1/aggregated_account_summary`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AggregatedAccountSummary {
  /// Main account identifier.
  main_account_id: AccountId,
  /// Combined total equity across funding account, sub-accounts, and vaults (USD).
  total_equity: Decimal,
  /// Aggregated spot balances across accounts.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  spot_balances: ThinVec<SpotBalance>,
  /// Vault LP investments held by the main account.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  vault_investments: ThinVec<VaultInvestment>,
  /// Combined balance across sub-accounts.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  total_sub_account_balance: Option<Decimal>,
  /// Combined equity across sub-accounts (USD).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  total_sub_account_equity: Option<Decimal>,
  /// Combined valuation across vault investments (USD).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  total_vault_investments_balance: Option<Decimal>,
  /// Combined available balance across sub-accounts (USD).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  total_sub_account_available_balance: Option<Decimal>,
  /// Total USD notional invested across vaults.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  total_usd_notional_invested: Option<Decimal>,
}

/// Request body for `POST /full/v1/set_derisk_mm_ratio`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SetDeriskMmRatioRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Desired ratio of de-risk margin to maintenance margin.
  ratio: Decimal,
}

/// Request body for `POST /full/v1/get_all_initial_leverage`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct GetAllInitialLeverageRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
}

/// Per-instrument initial leverage entry returned by `POST /full/v1/get_all_initial_leverage`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct InitialLeverageResult {
  /// Instrument symbol.
  instrument: InstrumentName,
  /// Active initial leverage setting.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "leverage", alias = "initial_leverage")
  )]
  initial_leverage: Decimal,
  /// Minimum allowed leverage on this instrument.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  min_leverage: Option<Decimal>,
  /// Maximum allowed leverage on this instrument.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_leverage: Option<Decimal>,
  /// Margin mode returned with the leverage settings.
  #[view(skip(get))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  margin_type: Option<Utf8Bytes>,
}

/// Request body for `POST /full/v1/set_initial_leverage`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SetInitialLeverageRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Instrument symbol to update.
  instrument: InstrumentName,
  /// Desired initial leverage multiplier.
  leverage: Decimal,
}

/// Response payload for `POST /full/v1/set_initial_leverage`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SetInitialLeverageResponse {
  /// Whether the leverage update succeeded.
  #[cfg_attr(
    feature = "serde",
    serde(deserialize_with = "crate::utils::serde::bool_or_string")
  )]
  success: bool,
}
