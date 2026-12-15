//! Error codes, uniform REST response envelopes, pagination, and parse/validation errors.

use core::fmt;

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;
use vitrina::View;

use crate::decimal::Decimal;
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::ids::Cursor;

/// Transparent numeric GRVT API error code (`i32`).
///
/// Matches documented GRVT gateway and matching-engine error codes via associated constants while
/// accepting unknown future codes without failing deserialization.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct ErrorCode(i32);

impl ErrorCode {
  /// HTTP 400 Bad Request (`400`).
  pub const BAD_REQUEST: Self = Self(400);
  /// HTTP 401 Unauthorized (`401`).
  pub const HTTP_UNAUTHORIZED: Self = Self(401);
  /// HTTP 403 Forbidden (`403`).
  pub const FORBIDDEN: Self = Self(403);
  /// HTTP 404 Not Found (`404`).
  pub const NOT_FOUND: Self = Self(404);
  /// HTTP 429 Too Many Requests (`429`).
  pub const HTTP_RATE_LIMITED: Self = Self(429);
  /// HTTP 500 Internal Server Error (`500`).
  pub const INTERNAL_SERVER_ERROR: Self = Self(500);

  /// Unauthenticated request (`1000`, HTTP 401).
  pub const UNAUTHENTICATED: Self = Self(1000);
  /// Authenticated caller is not authorized for the target resource (`1001`, HTTP 403).
  pub const UNAUTHORIZED: Self = Self(1001);
  /// Internal gateway or backend error (`1002`, HTTP 500).
  pub const INTERNAL_ERROR: Self = Self(1002);
  /// Malformed request or invalid argument (`1003`, HTTP 400; e.g. `WalletLogin` expiry > 5 min).
  pub const INVALID_REQUEST: Self = Self(1003);
  /// Pooled main-account rate limit exceeded (`1006`, HTTP 429).
  pub const RATE_LIMITED: Self = Self(1006);
  /// Client IP address is not on the API key whitelist (`1008`, HTTP 401).
  pub const IP_NOT_WHITELISTED: Self = Self(1008);

  /// Creates an [`ErrorCode`] from its raw numeric code.
  #[inline]
  pub const fn new(code: i32) -> Self {
    Self(code)
  }

  /// Returns the raw numeric error code.
  #[inline]
  pub const fn get(self) -> i32 {
    self.0
  }

  /// Returns `true` if this code represents rate limiting (`1006` or `429`).
  #[inline]
  pub const fn is_rate_limit(self) -> bool {
    matches!(self.0, 1006 | 429)
  }

  /// Returns `true` if this code indicates an authentication, authorization, or IP whitelist error.
  #[inline]
  pub const fn is_auth_error(self) -> bool {
    matches!(self.0, 1000 | 1001 | 1008 | 401 | 403)
  }
}

impl From<i32> for ErrorCode {
  #[inline]
  fn from(code: i32) -> Self {
    Self(code)
  }
}

impl From<ErrorCode> for i32 {
  #[inline]
  fn from(code: ErrorCode) -> Self {
    code.0
  }
}

impl fmt::Display for ErrorCode {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

/// Empty payload placeholder for void GRVT HTTP `POST` bodies (`{}`) and empty responses.
///
/// Accepts `null`, `{}`, or unit on deserialization and serializes as `{}`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct Empty;

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  impl Serialize for Empty {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let map = serializer.serialize_map(Some(0))?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for Empty {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct EmptyVisitor;

      impl<'de> Visitor<'de> for EmptyVisitor {
        type Value = Empty;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("null or an empty JSON object")
        }

        fn visit_unit<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(Empty)
        }

        fn visit_none<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(Empty)
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          #[cfg(feature = "strict-serde")]
          {
            struct RejectKey;

            impl Visitor<'_> for RejectKey {
              type Value = ();

              fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("no fields")
              }

              fn visit_str<E: DeError>(self, key: &str) -> Result<(), E> {
                Err(E::unknown_field(key, &[]))
              }
            }

            struct RejectKeySeed;

            impl<'de> serde::de::DeserializeSeed<'de> for RejectKeySeed {
              type Value = ();

              fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
                deserializer.deserialize_str(RejectKey)
              }
            }

            if map.next_key_seed(RejectKeySeed)?.is_some() {
              return Err(A::Error::custom("unexpected field in empty object"));
            }
          }
          #[cfg(not(feature = "strict-serde"))]
          while map
            .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
            .is_some()
          {}
          Ok(Empty)
        }
      }

      deserializer.deserialize_any(EmptyVisitor)
    }
  }
};

/// Error payload returned by GRVT REST endpoints on non-2xx responses
/// (`{"code": 1000, "message": "...", "status": 401}`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("GRVT API error {code} (HTTP {status}): {message}")]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ApiError {
  /// Numeric GRVT error code.
  code: ErrorCode,
  /// Human-readable server error message.
  #[view(new(into), get(const = false))]
  message: Utf8Bytes,
  /// HTTP status code echoed in the error body (for example, `401`).
  status: u16,
}

/// Standard GRVT REST response envelope (`{"result": T}`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ResultEnvelope<T> {
  /// Unwrapped endpoint payload.
  #[view(get(by = ref))]
  result: T,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl<T> ResultEnvelope<T> {
  /// Constructs a [`ResultEnvelope`] wrapping `result`.
  #[inline]
  pub const fn new(result: T) -> Self {
    Self { result }
  }

  /// Consumes the envelope and returns the inner payload.
  #[inline]
  pub fn into_result(self) -> T {
    self.result
  }
}

/// Cursor-paginated GRVT REST response envelope (`{"result": T, "next"?: "<base64url_cursor>"}`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(bound(deserialize = "T: Deserialize<'de>")))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PaginatedResult<T> {
  /// Page payload (typically `ThinVec<Item>`).
  #[view(get(by = ref))]
  result: T,
  /// Opaque Base64url JSON cursor for the next page (absent or empty on the final page).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  next: Option<Cursor>,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl<T> PaginatedResult<T> {
  /// Constructs a [`PaginatedResult`] with optional `next` cursor.
  #[inline]
  pub const fn new(result: T, next: Option<Cursor>) -> Self {
    Self { result, next }
  }

  /// Returns the non-empty continuation cursor, treating `None` and `Some("")` identically as end
  /// of pagination.
  #[inline]
  pub fn next_cursor(&self) -> Option<&Cursor> {
    self.next.as_ref().filter(|c| !c.as_str().is_empty())
  }

  /// Returns `true` if a non-empty continuation cursor is present.
  #[inline]
  pub fn has_next(&self) -> bool {
    self.next_cursor().is_some()
  }

  /// Consumes the envelope and returns `(result, next)`.
  #[inline]
  pub fn into_parts(self) -> (T, Option<Cursor>) {
    (self.result, self.next)
  }
}

/// Error returned when parsing a [`Decimal`] fails.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("invalid decimal value: {0}")]
pub struct ParseDecimalError(rust_decimal::Error);

impl ParseDecimalError {
  #[inline]
  pub(crate) const fn new(inner: rust_decimal::Error) -> Self {
    Self(inner)
  }
}

/// Error returned when parsing a closed enumeration from a wire string fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid value for {expected}")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct ParseEnumError {
  /// Name of the target enumeration type.
  expected: &'static str,
}

impl ParseEnumError {
  /// Creates a [`ParseEnumError`] naming the expected enum type.
  #[inline]
  pub const fn new(expected: &'static str) -> Self {
    Self { expected }
  }
}

/// Error returned when parsing or validating a 20-byte `0x`-prefixed EVM address fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid EVM address: expected 0x prefix followed by 40 hex digits")]
#[view(view = copy)]
pub struct InvalidEvmAddressError;

impl InvalidEvmAddressError {
  /// Creates a new [`InvalidEvmAddressError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}

/// Error returned when parsing or validating a `0x`-prefixed hexadecimal identifier fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid hex string: expected 0x prefix followed by valid ASCII hex digits")]
#[view(view = copy)]
pub struct InvalidHexError;

impl InvalidHexError {
  /// Creates a new [`InvalidHexError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}

/// Error returned when a GRVT builder fee is negative or overflows EIP-712 centibeeps (`u32`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid builder fee {fee}: must be non-negative and fit in u32 centibeeps (10^4 scale)")]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct InvalidBuilderFeeError {
  /// The rejected builder fee fraction.
  fee: Decimal,
}

/// Error returned when an ECDSA signature recovery byte `v` is neither `27` nor `28`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid ECDSA signature recovery id {v}: expected 27 or 28")]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct InvalidSignatureRecoveryError {
  /// The rejected recovery identifier.
  v: u8,
}
