//! Edge authentication and session credential models (`https://edge.grvt.io/auth/*`).

use core::fmt;

use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  ids::{AccountId, EvmAddress, TimestampMs},
  rest::trading::Signature,
};

/// Request body for `POST https://edge.grvt.io/auth/api_key/login`.
///
/// The `Debug` implementation redacts `api_key` so credentials are never printed to logs.
#[derive(Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ApiKeyLoginRequest {
  /// GRVT API key issued for the funding or trading account.
  #[view(new(into), get(const = false))]
  api_key: Utf8Bytes,
}

impl fmt::Debug for ApiKeyLoginRequest {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("ApiKeyLoginRequest")
      .field("api_key", &"[REDACTED]")
      .finish()
  }
}

/// Request body for `POST https://edge.grvt.io/auth/wallet/login`.
///
/// Carries an EIP-712 `WalletLogin(address signer, uint32 nonce, int64 expiration)` signature
/// whose expiration must be at most 5 minutes ahead of server time (else HTTP 400 `code: 1003`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WalletLoginRequest {
  /// Wallet address being authenticated (`0x`-prefixed 20-byte EVM address).
  address: EvmAddress,
  /// EIP-712 signature payload over `WalletLogin`.
  signature: Signature,
}

/// Authenticated GRVT session credentials extracted from `Set-Cookie: gravity=...; Expires=...`
/// and the `X-Grvt-Account-Id` response header.
///
/// The `Debug` implementation redacts `gravity_cookie` so session tokens are never printed to logs.
#[derive(Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SessionCredentials {
  /// Opaque `gravity` session cookie token.
  #[view(new(into), get(const = false))]
  gravity_cookie: Utf8Bytes,
  /// Main funding account identifier returned in `X-Grvt-Account-Id`.
  account_id: AccountId,
  /// Cookie expiration timestamp in Unix milliseconds.
  expires_at: TimestampMs,
}

impl SessionCredentials {
  /// Returns `true` if the session has already reached or passed `expires_at` at `now`.
  #[inline]
  pub const fn is_expired(&self, now: TimestampMs) -> bool {
    now.as_millis() >= self.expires_at.as_millis()
  }

  /// Returns `true` if the remaining lifetime at `now` is at or below `lead_time_ms` (for example,
  /// `60_000` ms proactive refresh window).
  #[inline]
  pub const fn needs_refresh(&self, now: TimestampMs, lead_time_ms: i64) -> bool {
    match self.expires_at.as_millis().checked_sub(now.as_millis()) {
      Some(remaining) => remaining <= lead_time_ms,
      None => true,
    }
  }
}

impl fmt::Debug for SessionCredentials {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("SessionCredentials")
      .field("gravity_cookie", &"[REDACTED]")
      .field("account_id", &self.account_id)
      .field("expires_at", &self.expires_at)
      .finish()
  }
}
