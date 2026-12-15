//! GRVT Vault investment, token burn, redemption, redemption-queue, and manager history models
//! (`https://trades.grvt.io/full/v1/vault_*`).

use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  ids::{AccountId, CurrencySymbol, Cursor, TimestampNs, VaultId},
  rest::trading::Signature,
};

/// Request body for `POST /full/v1/vault_invest`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultInvestRequest {
  /// Investor main funding account identifier.
  main_account_id: AccountId,
  /// Target GRVT vault identifier.
  vault_id: VaultId,
  /// Collateral currency symbol (for example, `"USDT"`).
  currency: CurrencySymbol,
  /// Amount of collateral tokens to invest.
  num_tokens: Decimal,
  /// Signed EIP-712 investment authorization payload.
  signature: Signature,
}

/// Request body for `POST /full/v1/vault_burn_tokens`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultBurnTokensRequest {
  /// Investor main funding account identifier.
  main_account_id: AccountId,
  /// Target GRVT vault identifier.
  vault_id: VaultId,
  /// Underlying currency symbol.
  currency: CurrencySymbol,
  /// Amount of LP tokens to burn.
  num_tokens: Decimal,
  /// Signed EIP-712 burn authorization payload.
  signature: Signature,
}

/// Request body for `POST /full/v1/vault_redeem`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultRedeemRequest {
  /// Investor main funding account identifier.
  main_account_id: AccountId,
  /// Target GRVT vault identifier.
  vault_id: VaultId,
  /// Underlying currency symbol.
  currency: CurrencySymbol,
  /// Amount of vault shares to redeem.
  num_tokens: Decimal,
  /// Signed EIP-712 redemption authorization payload.
  signature: Signature,
}

/// Request body for `POST /full/v1/vault_redeem_cancel`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultRedeemCancelRequest {
  /// Investor main funding account identifier.
  main_account_id: AccountId,
  /// Target GRVT vault identifier.
  vault_id: VaultId,
}

/// Typed dispatch union covering all four mutating GRVT vault endpoints (`/full/v1/vault_invest`,
/// `/full/v1/vault_burn_tokens`, `/full/v1/vault_redeem`, `/full/v1/vault_redeem_cancel`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum VaultRequest {
  /// Invest collateral into a vault (`POST /full/v1/vault_invest`).
  Invest(VaultInvestRequest),
  /// Burn LP tokens (`POST /full/v1/vault_burn_tokens`).
  BurnTokens(VaultBurnTokensRequest),
  /// Request share redemption (`POST /full/v1/vault_redeem`).
  Redeem(VaultRedeemRequest),
  /// Cancel a queued redemption (`POST /full/v1/vault_redeem_cancel`).
  RedeemCancel(VaultRedeemCancelRequest),
}

impl VaultRequest {
  /// Returns the canonical `/full/v1/...` endpoint path for this vault mutation.
  #[inline]
  pub const fn endpoint_path(&self) -> &'static str {
    match self {
      Self::Invest(_) => "/full/v1/vault_invest",
      Self::BurnTokens(_) => "/full/v1/vault_burn_tokens",
      Self::Redeem(_) => "/full/v1/vault_redeem",
      Self::RedeemCancel(_) => "/full/v1/vault_redeem_cancel",
    }
  }
}

/// Request body for `POST /full/v1/vault_investor_summary`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultInvestorSummaryRequest {
  /// Investor main funding account identifier.
  main_account_id: AccountId,
  /// Target GRVT vault identifier.
  vault_id: VaultId,
}

/// Investor position summary returned by `POST /full/v1/vault_investor_summary`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultInvestorSummary {
  /// Target vault identifier.
  vault_id: VaultId,
  /// Investor main account identifier.
  investor_id: AccountId,
  /// LP tokens currently held.
  num_lp_tokens: Decimal,
  /// Current LP token share price.
  share_price: Decimal,
  /// USD notional value invested.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  usd_notional_invested: Option<Decimal>,
  /// Unrealized investor PnL.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  unrealized_pnl: Option<Decimal>,
  /// Realized investor PnL.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  realized_pnl: Option<Decimal>,
}

/// Request body for `POST /full/v1/vault_view_redemption_queue`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultViewRedemptionQueueRequest {
  /// Target vault identifier.
  vault_id: VaultId,
  /// Optional investor account filter.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  investor_id: Option<AccountId>,
}

/// Queued vault redemption item returned by `POST /full/v1/vault_view_redemption_queue`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultRedemptionQueueItem {
  /// Investor main account identifier.
  investor_id: AccountId,
  /// Target vault identifier.
  vault_id: VaultId,
  /// Redemption request timestamp in Unix nanoseconds.
  req_time: TimestampNs,
  /// Number of LP shares queued for redemption.
  shares: Decimal,
  /// Earliest eligible settlement timestamp in Unix nanoseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  min_redemption_time: Option<TimestampNs>,
  /// Whether this entry was created by automated redemption.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_automated_redeem: Option<bool>,
}

/// Request body for `POST /full/v1/vault_manager_investor_history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultManagerInvestorHistoryRequest {
  /// Target vault identifier.
  vault_id: VaultId,
  /// Restrict results to the vault manager's own investments when `Some(true)`.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  only_own_investments: Option<bool>,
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
  /// Maximum number of history items per page.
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

/// Investor activity record returned by `POST /full/v1/vault_manager_investor_history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct VaultManagerInvestorHistoryItem {
  /// Event timestamp in Unix nanoseconds.
  event_time: TimestampNs,
  /// Investor off-chain account identifier.
  off_chain_account_id: AccountId,
  /// Target vault identifier.
  vault_id: VaultId,
  /// Event classification string (for example, `"INVEST"` or `"REDEEM"`).
  #[view(get(const = false))]
  event_type: Utf8Bytes,
  /// Share price at event time.
  price: Decimal,
  /// Share quantity involved in the event.
  size: Decimal,
  /// Realized PnL settled by this event, if applicable.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  realized_pnl: Option<Decimal>,
  /// Performance fee charged on this event, if applicable.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  performance_fee: Option<Decimal>,
}
