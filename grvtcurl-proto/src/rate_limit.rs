//! GRVT rate-limit header parsing and deterministic pooled main-account request weight budgets
//! built on `tidecurl_utils::SlidingWindowBudget`.

use core::time::Duration;

use tidecurl_utils::parse_retry_after_secs;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{SlidingWindowBudget, SlidingWindowConfig};
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::network::{DEFAULT_RATE_LIMIT_MAX_WEIGHT, DEFAULT_RATE_LIMIT_WINDOW_MS};
use crate::network::{RETRY_AFTER_HEADER, X_RATELIMIT_REMAINING_HEADER, X_RATELIMIT_RESET_HEADER};

/// Parsed GRVT rate-limit response headers (`Retry-After`, `X-RateLimit-Remaining`,
/// `X-RateLimit-Reset`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, get(const, attrs(inline)))]
pub struct GrvtResponseHeaders {
  /// Optional retry-after backoff duration emitted on HTTP `429` responses.
  retry_after: Option<Duration>,
  /// Optional server-reported remaining request allowance in the current window.
  ratelimit_remaining: Option<u32>,
  /// Optional server-reported window reset duration in seconds.
  ratelimit_reset_secs: Option<u64>,
}

impl GrvtResponseHeaders {
  /// Parses GRVT rate-limit headers from any `(name, value)` iterator using ASCII case-insensitive
  /// matching.
  pub fn parse<I, K, V>(headers: I) -> Self
  where
    I: IntoIterator<Item = (K, V)>,
    K: AsRef<str>,
    V: AsRef<str>,
  {
    let mut out = Self::default();
    for (name, value) in headers {
      let key = name.as_ref();
      let val = value.as_ref().trim();
      if key.eq_ignore_ascii_case(RETRY_AFTER_HEADER) {
        out.retry_after = parse_retry_after_secs(val);
      } else if key.eq_ignore_ascii_case(X_RATELIMIT_REMAINING_HEADER) {
        out.ratelimit_remaining = val.parse::<u32>().ok();
      } else if key.eq_ignore_ascii_case(X_RATELIMIT_RESET_HEADER) {
        out.ratelimit_reset_secs = val.parse::<u64>().ok();
      }
    }
    out
  }
}

/// Deterministic sliding-window request weight budget for GRVT pooled main-account rate limits.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitBudget {
  inner: SlidingWindowBudget,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl RateLimitBudget {
  /// Creates a [`RateLimitBudget`] with a custom [`SlidingWindowConfig`].
  #[inline]
  pub const fn new(config: SlidingWindowConfig) -> Self {
    Self {
      inner: SlidingWindowBudget::new(config),
    }
  }

  /// Creates a [`RateLimitBudget`] initialized to GRVT's default pooled budget (`1500` weight /
  /// 60 s).
  #[inline]
  pub const fn grvt_default() -> Self {
    Self::new(SlidingWindowConfig::new(
      DEFAULT_RATE_LIMIT_MAX_WEIGHT,
      DEFAULT_RATE_LIMIT_WINDOW_MS,
    ))
  }

  /// Returns the active [`SlidingWindowConfig`].
  #[inline]
  pub const fn config(&self) -> SlidingWindowConfig {
    self.inner.config()
  }

  /// Returns the currently used weight in the active window at `now_ms`.
  #[inline]
  pub fn used(&mut self, now_ms: u64) -> u32 {
    self.inner.used(now_ms)
  }

  /// Returns the remaining available weight at `now_ms`.
  #[inline]
  pub fn remaining(&mut self, now_ms: u64) -> u32 {
    self.inner.remaining(now_ms)
  }

  /// Returns `true` if `weight` units can be acquired immediately at `now_ms`.
  #[inline]
  pub fn can_acquire(&mut self, now_ms: u64, weight: u32) -> bool {
    self.inner.can_acquire(now_ms, weight)
  }

  /// Returns `None` if `weight` is immediately available, or `Some(wait)` otherwise.
  #[inline]
  pub fn retry_after(&mut self, now_ms: u64, weight: u32) -> Option<Duration> {
    self.inner.retry_after(now_ms, weight)
  }

  /// Attempts to consume `weight` units at `now_ms`.
  #[inline]
  pub fn try_acquire(&mut self, now_ms: u64, weight: u32) -> Result<(), Duration> {
    self.inner.try_acquire(now_ms, weight)
  }

  /// Reconciles local budget accounting with authoritative GRVT response headers at `now_ms`.
  pub fn sync_from_headers(&mut self, now_ms: u64, headers: &GrvtResponseHeaders) {
    if let Some(retry) = headers.retry_after() {
      self.inner.block_for_secs(now_ms, retry.as_secs());
    }
    if let Some(remaining) = headers.ratelimit_remaining() {
      self
        .inner
        .reconcile_server_remaining(now_ms, remaining, headers.ratelimit_reset_secs());
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Default for RateLimitBudget {
  #[inline]
  fn default() -> Self {
    Self::grvt_default()
  }
}
