//! REST `/full/v1` (plus opt-in `/lite/v1`) and `/auth/*` request and response wire models.

/// Authentication and session credential payloads (`POST /auth/api_key/login`,
/// `POST /auth/wallet/login`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod auth;

/// Public Market Data REST models (`https://market-data.grvt.io/full/v1/*`) and opt-in `lite`
/// wire codecs.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod market;

/// Authenticated Trade Data models (`https://trades.grvt.io/full/v1/*`): orders, multi-leg
/// payloads, Builder Fee specs, EIP-712 signatures, and re-exported account, transfer, and vault
/// models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod trading;

/// Positions, fills, funding payments, sub-account/funding/aggregated summaries, and risk/leverage
/// configuration models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod account;

/// Deposits, internal transfers, and L1/L2 withdrawal request and history models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod transfer;

/// GRVT Vault investment, redemption, redemption-queue, and manager history models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod vault;
