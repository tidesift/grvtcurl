//! GRVT deployment environments, logical REST/WebSocket hosts, EIP-712 domain constants,
//! cookie-session headers, and timing limits.

use core::fmt;

pub use grvtcurl_types::Environment;
use vitrina::View;

/// EIP-712 domain name for GRVT Exchange (`"GRVT Exchange"`).
pub const EIP712_DOMAIN_NAME: &str = "GRVT Exchange";

/// EIP-712 domain version for GRVT Exchange (`"0"`).
pub const EIP712_DOMAIN_VERSION: &str = "0";

/// HTTP request header carrying the authenticated session cookie (`cookie`).
pub const COOKIE_HEADER: &str = "cookie";

/// HTTP response header setting the authenticated session cookie (`set-cookie`).
pub const SET_COOKIE_HEADER: &str = "set-cookie";

/// Session cookie attribute name issued by `/auth/api_key/login` and `/auth/wallet/login`.
pub const GRAVITY_COOKIE_NAME: &str = "gravity";

/// HTTP header carrying the GRVT main funding account identifier (`x-grvt-account-id`).
pub const X_GRVT_ACCOUNT_ID_HEADER: &str = "x-grvt-account-id";

/// Standard HTTP `retry-after` header name.
pub const RETRY_AFTER_HEADER: &str = "retry-after";

/// Optional rate-limit remaining header (`x-ratelimit-remaining`).
pub const X_RATELIMIT_REMAINING_HEADER: &str = "x-ratelimit-remaining";

/// Optional rate-limit reset header (`x-ratelimit-reset`).
pub const X_RATELIMIT_RESET_HEADER: &str = "x-ratelimit-reset";

/// Default proactive cookie session refresh lead window in milliseconds (`60_000` ms = 1 min).
pub const DEFAULT_SESSION_REFRESH_LEAD_MS: i64 = 60_000;

/// Fallback cookie TTL in milliseconds (`3_600_000` ms = 1 hour) when neither `Max-Age` nor
/// `Expires` is present in `Set-Cookie`.
pub const DEFAULT_SESSION_TTL_MS: i64 = 3_600_000;

/// Maximum forward expiration horizon permitted for `POST /auth/wallet/login` (`5` minutes in
/// nanoseconds). Exceeding this causes HTTP 400 `code: 1003`.
pub const MAX_WALLET_LOGIN_EXPIRY_NS: i64 = 300_000_000_000;

/// Maximum `time_to_live_ms` permitted on `POST /full/v1/cancel_order` (`5_000` ms).
pub const MAX_CANCEL_TTL_MS: u64 = 5_000;

/// Default pooled main-account request weight budget per minute (`1500`).
pub const DEFAULT_RATE_LIMIT_MAX_WEIGHT: u32 = 1_500;

/// Default rate-limit sliding window duration in milliseconds (`60_000` ms = 1 minute).
pub const DEFAULT_RATE_LIMIT_WINDOW_MS: u64 = 60_000;

/// Logical GRVT service host targeted by a REST operation or WebSocket session.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum EndpointHost {
  /// Edge authentication host (`https://edge.grvt.io` -> `/auth/*`).
  #[view(str = "edge-rest")]
  EdgeRest,
  /// Public Market Data REST host (`https://market-data.grvt.io` -> `/full/v1/*`).
  #[view(str = "market-data-rest")]
  MarketDataRest,
  /// Authenticated Trade Data REST host (`https://trades.grvt.io` -> `/full/v1/*`).
  #[view(str = "trades-rest")]
  TradesRest,
  /// Public Market Data `/ws/full` WebSocket endpoint.
  #[view(str = "market-data-ws")]
  MarketDataWs,
  /// Authenticated Trade Data `/ws/full` WebSocket endpoint.
  #[view(str = "trades-ws")]
  TradesWs,
  /// Compact public Market Data `/ws/lite` WebSocket endpoint.
  #[view(str = "market-data-lite-ws")]
  MarketDataLiteWs,
  /// Compact authenticated Trade Data `/ws/lite` WebSocket endpoint.
  #[view(str = "trades-lite-ws")]
  TradesLiteWs,
}

impl EndpointHost {
  /// Returns the canonical base URL for this host on `environment`.
  #[inline]
  pub const fn default_url(self, environment: Environment) -> &'static str {
    match self {
      Self::EdgeRest => environment.edge_host(),
      Self::MarketDataRest => environment.market_data_host(),
      Self::TradesRest => environment.trades_host(),
      Self::MarketDataWs => environment.market_data_ws_url(),
      Self::TradesWs => environment.trades_ws_url(),
      Self::MarketDataLiteWs => environment.market_data_lite_ws_url(),
      Self::TradesLiteWs => environment.trades_lite_ws_url(),
    }
  }
}

impl fmt::Display for EndpointHost {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.as_str())
  }
}
