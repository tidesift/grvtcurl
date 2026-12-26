#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, allow(unused_attributes))]
#![deny(missing_docs)]

#[cfg(all(not(feature = "std"), not(test), feature = "alloc"))]
extern crate alloc as std;

#[cfg(all(not(feature = "std"), test))]
#[allow(unused_extern_crates, reason = "unit tests use std in no_std builds")]
extern crate std;

/// The version of this crate, as `Cargo.toml` declares it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(any(feature = "std", feature = "alloc"))]
#[inline]
pub(crate) fn utf8_from_string(s: std::string::String) -> packvec::Utf8Bytes {
  #[cfg(target_has_atomic = "ptr")]
  {
    packvec::Utf8Bytes::from(s)
  }
  #[cfg(not(target_has_atomic = "ptr"))]
  {
    packvec::Utf8Bytes::copy_from_str(s.as_str())
  }
}

#[macro_use]
mod macros;

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod utils;

/// Exact base-10 decimal seam for GRVT wire values.
pub mod decimal;

/// Closed and open protocol enumerations for GRVT REST and WebSocket APIs.
pub mod enums;

/// Error codes, uniform REST response envelopes, pagination, and parse/validation errors.
pub mod error;

/// Strongly-typed GRVT identifiers, nonces, EVM/hex primitives, and unit-explicit timestamps.
pub mod ids;

/// REST `/full/v1` (plus opt-in `/lite/v1`) and `/auth/*` request and response wire models.
pub mod rest;

/// WebSocket JSON-RPC 2.0 request, subscription, acknowledgement, and push feed models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod ws;

pub use decimal::Decimal;
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use enums::{
  AssetClass, DepositStatus, FundingType, InstrumentStatus, Kind, MarginType, MarketSession,
  OrderRejectReason, OrderStatus, SettlementPeriod, TransferType, WithdrawalStatus,
};
pub use enums::{
  DayOfWeek, Environment, KlineInterval, KlineType, TimeInForce, TriggerBy, TriggerType, Venue,
  WsMethod, WsStream,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use error::{ApiError, PaginatedResult, ResultEnvelope};
pub use error::{
  Empty, ErrorCode, InvalidBuilderFeeError, InvalidEvmAddressError, InvalidHexError,
  InvalidSignatureRecoveryError, ParseDecimalError, ParseEnumError,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use ids::{
  AccountId, ClientOrderId, CurrencySymbol, Cursor, EvmAddress, HexBytes32, InstrumentHash,
  InstrumentName, NonZeroAddress, OrderId, TradeId, VaultId,
};
pub use ids::{CurrencyId, Nonce, SequenceNumber, SubAccountId, TimestampMs, TimestampNs};
pub use packvec::{ThinVec, Utf8Bytes};

#[cfg(test)]
mod tests;
