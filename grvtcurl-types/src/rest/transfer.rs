//! Deposits, internal transfers, and L1/L2 withdrawal request and history models
//! (`https://trades.grvt.io/full/v1/*`).

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{DepositStatus, TransferType, WithdrawalStatus},
  ids::{AccountId, CurrencySymbol, Cursor, EvmAddress, HexBytes32, SubAccountId, TimestampNs},
  rest::trading::Signature,
};

/// Request body for `POST /full/v1/transfer` (signed with EIP-712 `Transfer`).
///
/// Use [`SubAccountId::MAIN`] (`0`) for `from_sub_account_id` or `to_sub_account_id` when
/// transferring to or from the main funding account.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TransferRequest {
  /// Source main funding account identifier.
  from_account_id: AccountId,
  /// Source sub-account identifier (`"0"` for main account).
  from_sub_account_id: SubAccountId,
  /// Destination main funding account identifier.
  to_account_id: AccountId,
  /// Destination sub-account identifier (`"0"` for main account).
  to_sub_account_id: SubAccountId,
  /// Transferred currency symbol (for example, `"USDT"`).
  currency: CurrencySymbol,
  /// Amount of tokens to transfer in currency decimal units.
  num_tokens: Decimal,
  /// EIP-712 `Transfer` signature payload.
  signature: Signature,
  /// Optional transfer classification (`STANDARD`, bridge, or vault transfer).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  transfer_type: Option<TransferType>,
  /// Optional opaque JSON metadata string for bridge or partner transfers.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  transfer_metadata: Option<Utf8Bytes>,
}

/// Response payload for `POST /full/v1/transfer`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TransferResponse {
  /// Whether the transfer request was accepted.
  #[cfg_attr(
    feature = "serde",
    serde(deserialize_with = "crate::utils::serde::bool_or_string")
  )]
  ack: bool,
  /// Assigned ledger transaction identifier, if returned.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tx_id: Option<Utf8Bytes>,
}

/// Historical or real-time transfer record returned by `POST /full/v1/transfer_history` and
/// WebSocket `v1.transfer`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TransferRecord {
  /// Unique ledger transaction identifier.
  #[view(get(const = false))]
  tx_id: Utf8Bytes,
  /// Source main funding account identifier.
  from_account_id: AccountId,
  /// Source sub-account identifier (`"0"` for main account).
  from_sub_account_id: SubAccountId,
  /// Destination main funding account identifier.
  to_account_id: AccountId,
  /// Destination sub-account identifier (`"0"` for main account).
  to_sub_account_id: SubAccountId,
  /// Transferred currency symbol.
  currency: CurrencySymbol,
  /// Transferred token amount.
  num_tokens: Decimal,
  /// Associated EIP-712 transfer signature, if returned.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  signature: Option<Signature>,
  /// Execution timestamp in Unix nanoseconds.
  event_time: TimestampNs,
  /// Transfer classification.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  transfer_type: Option<TransferType>,
  /// Optional serialized metadata string.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  transfer_metadata: Option<Utf8Bytes>,
}

/// Request body for `POST /full/v1/transfer_history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TransferHistoryRequest {
  /// Filter by currency symbols.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  currency: Option<ThinVec<CurrencySymbol>>,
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
  /// Maximum number of transfer rows per page.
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
  /// Filter for a specific ledger transaction identifier.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tx_id: Option<Utf8Bytes>,
  /// Optional main account filter.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  main_account_id: Option<AccountId>,
}

/// Deposit record returned by `POST /full/v1/deposit_history` and WebSocket `v1.deposit`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DepositRecord {
  /// Ethereum Layer 1 transaction hash (`l_1_hash`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  l_1_hash: Option<HexBytes32>,
  /// GRVT / zkSync Layer 2 transaction hash (`l_2_hash`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  l_2_hash: Option<HexBytes32>,
  /// Credited main funding account identifier.
  to_account_id: AccountId,
  /// Deposited currency symbol.
  currency: CurrencySymbol,
  /// Deposited token amount.
  num_tokens: Decimal,
  /// Deposit initiation timestamp in Unix nanoseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  initiated_time: Option<TimestampNs>,
  /// Deposit confirmation timestamp in Unix nanoseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  confirmed_time: Option<TimestampNs>,
  /// Source EVM wallet address.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  from_address: Option<EvmAddress>,
  /// Current deposit lifecycle status.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status: Option<DepositStatus>,
}

/// Request body for `POST /full/v1/deposit_history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DepositHistoryRequest {
  /// Filter by currency symbols.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  currency: Option<ThinVec<CurrencySymbol>>,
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
  /// Maximum number of deposit rows per page.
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
  /// Optional main account filter.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  main_account_id: Option<AccountId>,
}

/// Request body for `POST /full/v1/withdrawal` (signed with EIP-712 `Withdrawal`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WithdrawalRequest {
  /// Source main funding account identifier.
  from_account_id: AccountId,
  /// Destination L1 Ethereum address (`0x`-prefixed 20-byte hex).
  to_eth_address: EvmAddress,
  /// Withdrawn currency symbol (for example, `"USDT"`).
  currency: CurrencySymbol,
  /// Amount of tokens to withdraw in currency decimal units.
  num_tokens: Decimal,
  /// EIP-712 `Withdrawal` signature payload.
  signature: Signature,
}

/// Response payload for `POST /full/v1/withdrawal`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WithdrawalResponse {
  /// Whether the withdrawal request was accepted.
  #[cfg_attr(
    feature = "serde",
    serde(deserialize_with = "crate::utils::serde::bool_or_string")
  )]
  ack: bool,
}

/// Withdrawal record returned by `POST /full/v1/withdrawal_history` and WebSocket `v1.withdrawal`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WithdrawalRecord {
  /// Ledger transaction identifier, if assigned.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tx_id: Option<Utf8Bytes>,
  /// Source main funding account identifier.
  from_account_id: AccountId,
  /// Destination Ethereum wallet address.
  to_eth_address: EvmAddress,
  /// Withdrawn currency symbol.
  currency: CurrencySymbol,
  /// Withdrawn token amount.
  num_tokens: Decimal,
  /// Associated EIP-712 withdrawal signature, if returned.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  signature: Option<Signature>,
  /// Finalized Layer 1 transaction hash (`l_1_hash`), absent while pending.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  l_1_hash: Option<HexBytes32>,
  /// Layer 2 transaction hash (`l_2_hash`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  l_2_hash: Option<HexBytes32>,
  /// Withdrawal initiation timestamp in Unix nanoseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  initiated_time: Option<TimestampNs>,
  /// Withdrawal confirmation timestamp in Unix nanoseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  confirmed_time: Option<TimestampNs>,
  /// Current withdrawal lifecycle status.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status: Option<WithdrawalStatus>,
}

/// Request body for `POST /full/v1/withdrawal_history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WithdrawalHistoryRequest {
  /// Filter by currency symbols.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  currency: Option<ThinVec<CurrencySymbol>>,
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
  /// Maximum number of withdrawal rows per page.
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
  /// Optional main account filter.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  main_account_id: Option<AccountId>,
}
