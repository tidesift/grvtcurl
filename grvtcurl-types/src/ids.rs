//! Strongly-typed GRVT identifiers, nonces, EVM/hex primitives, and unit-explicit timestamps.

use core::{fmt, str::FromStr};

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::error::{InvalidEvmAddressError, InvalidHexError};

str_int_id_newtype!(
  /// Numeric GRVT trading sub-account identifier (`u64`), serialized as a decimal JSON string
  /// (`"8289849667772468"`) on REST/WS wire JSON and encoded as `uint64` inside EIP-712 payloads.
  ///
  /// Transfers to or from the main funding account use [`SubAccountId::MAIN`] (`0` / `"0"`).
  SubAccountId(u64),
  "a stringified u64 sub-account ID"
);

impl SubAccountId {
  /// Sentinel sub-account identifier (`0`) denoting the main funding account on transfers.
  pub const MAIN: Self = Self(0);

  /// Returns `true` if this identifier denotes the main funding account (`0`).
  #[inline]
  pub const fn is_main(self) -> bool {
    self.0 == 0
  }
}

str_int_id_newtype!(
  /// WebSocket stream sequence number (`u64`), encoded as a decimal JSON string (`"0"`, `"260051"`)
  /// on GRVT push envelopes and subscribe acknowledgements.
  ///
  /// Snapshot frames carry [`SequenceNumber::ZERO`] (`"0"`).
  SequenceNumber(u64),
  "a stringified u64 sequence number"
);

impl SequenceNumber {
  /// Sentinel sequence number (`0`) carried by WebSocket snapshot frames.
  pub const ZERO: Self = Self(0);

  /// Returns `true` if this sequence number marks a snapshot frame (`0`).
  #[inline]
  pub const fn is_snapshot(self) -> bool {
    self.0 == 0
  }

  /// Returns the next consecutive sequence number, or `None` on overflow.
  #[inline]
  pub const fn checked_next(self) -> Option<Self> {
    match self.0.checked_add(1) {
      Some(next) => Some(Self(next)),
      None => None,
    }
  }
}

int_id_newtype!(
  /// EIP-712 single-use signature nonce (`u32`, serialized as a JSON integer).
  Nonce(u32)
);

int_id_newtype!(
  /// Numeric GRVT currency identifier (`u32`, e.g., `USDT = 3`, `GHYLD = 256`) required for
  /// `Transfer` and `Withdrawal` EIP-712 signing.
  CurrencyId(u32)
);

impl CurrencyId {
  /// Verified GRVT currency identifier for `USDT` (`3`).
  pub const USDT: Self = Self(3);
}

/// Unix epoch timestamp in **nanoseconds** (`i64`), encoded strictly as a quoted decimal JSON
/// string (`"1797008271045564077"`).
///
/// GRVT encodes all REST/WS timestamps (`create_time`, `event_time`, `open_time`, `close_time`,
/// `funding_time`, `next_funding_time`, `signature.expiration`) as quoted nanosecond strings so
/// IEEE-754 `f64` JSON parsers cannot silently truncate precision.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct TimestampNs(i64);

impl TimestampNs {
  /// Sentinel zero timestamp (`0`).
  pub const ZERO: Self = Self(0);

  /// Number of nanoseconds in one millisecond (`1_000_000`).
  pub const NANOS_PER_MILLI: i64 = 1_000_000;

  /// Number of nanoseconds in one second (`1_000_000_000`).
  pub const NANOS_PER_SEC: i64 = 1_000_000_000;

  /// Creates a [`TimestampNs`] from raw Unix nanoseconds.
  #[inline]
  pub const fn new(nanos: i64) -> Self {
    Self(nanos)
  }

  /// Returns the raw Unix nanoseconds value.
  #[inline]
  pub const fn as_nanos(self) -> i64 {
    self.0
  }

  /// Converts to [`TimestampMs`], truncating sub-millisecond nanoseconds toward zero.
  #[inline]
  pub const fn as_millis_trunc(self) -> TimestampMs {
    TimestampMs::new(self.0 / Self::NANOS_PER_MILLI)
  }

  /// Converts to whole Unix seconds, truncating toward zero.
  #[inline]
  pub const fn as_secs_trunc(self) -> i64 {
    self.0 / Self::NANOS_PER_SEC
  }

  /// Returns `true` if this timestamp equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }

  /// Checked addition of `delta_nanos`, returning `None` on overflow.
  #[inline]
  pub const fn checked_add_nanos(self, delta_nanos: i64) -> Option<Self> {
    match self.0.checked_add(delta_nanos) {
      Some(ns) => Some(Self(ns)),
      None => None,
    }
  }

  /// Checked subtraction of `delta_nanos`, returning `None` on underflow.
  #[inline]
  pub const fn checked_sub_nanos(self, delta_nanos: i64) -> Option<Self> {
    match self.0.checked_sub(delta_nanos) {
      Some(ns) => Some(Self(ns)),
      None => None,
    }
  }
}

impl From<i64> for TimestampNs {
  #[inline]
  fn from(nanos: i64) -> Self {
    Self(nanos)
  }
}

impl From<TimestampNs> for i64 {
  #[inline]
  fn from(ts: TimestampNs) -> Self {
    ts.0
  }
}

impl fmt::Display for TimestampNs {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TimestampNs {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<i64>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for TimestampNs {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.collect_str(&self.0)
    }
  }

  impl<'de> Deserialize<'de> for TimestampNs {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct TimestampNsVisitor;

      impl Visitor<'_> for TimestampNsVisitor {
        type Value = TimestampNs;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a quoted Unix nanosecond integer string")
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value
            .parse::<i64>()
            .map(TimestampNs)
            .map_err(|_| E::custom(format_args!("invalid Unix nanosecond timestamp `{value}`")))
        }
      }

      deserializer.deserialize_str(TimestampNsVisitor)
    }
  }
};

/// Unix epoch timestamp or duration in **milliseconds** (`i64`).
///
/// Used for session expiry tracking (`SessionCredentials::expires_at`), dead-man's-switch
/// countdowns (`CancelOnDisconnectRequest`), and millisecond stream refresh intervals.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct TimestampMs(i64);

impl TimestampMs {
  /// Sentinel zero timestamp (`0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`TimestampMs`] from raw Unix milliseconds.
  #[inline]
  pub const fn new(millis: i64) -> Self {
    Self(millis)
  }

  /// Returns the raw Unix milliseconds value.
  #[inline]
  pub const fn as_millis(self) -> i64 {
    self.0
  }

  /// Converts to [`TimestampNs`], returning `None` on signed 64-bit overflow.
  #[inline]
  pub const fn to_nanos(self) -> Option<TimestampNs> {
    match self.0.checked_mul(TimestampNs::NANOS_PER_MILLI) {
      Some(ns) => Some(TimestampNs::new(ns)),
      None => None,
    }
  }

  /// Converts to whole Unix seconds, truncating toward zero.
  #[inline]
  pub const fn as_secs_trunc(self) -> i64 {
    self.0 / 1_000
  }

  /// Returns `true` if this timestamp equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }
}

impl From<i64> for TimestampMs {
  #[inline]
  fn from(millis: i64) -> Self {
    Self(millis)
  }
}

impl From<TimestampMs> for i64 {
  #[inline]
  fn from(ts: TimestampMs) -> Self {
    ts.0
  }
}

impl fmt::Display for TimestampMs {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TimestampMs {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<i64>().map(Self)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Main GRVT funding account identifier (`X-Grvt-Account-Id`, `main_account_id`,
  /// `from_account_id`, `to_account_id`).
  AccountId
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Readable GRVT instrument name (for example, `BTC_USDT_Perp` or `ETH_USDT_Perp`).
  InstrumentName
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// `0x`-prefixed hexadecimal asset ID used in EIP-712 `OrderLeg.assetID` (for example,
  /// `"0x030501"` for `BTC_USDT_Perp`).
  InstrumentHash
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl InstrumentHash {
  /// Validates and constructs an [`InstrumentHash`] (`0x` followed by 1 to 64 ASCII hex digits).
  #[inline]
  pub fn try_new(value: impl AsRef<str>) -> Result<Self, InvalidHexError> {
    let s = value.as_ref();
    if Self::is_valid_str(s) {
      Ok(Self(Utf8Bytes::copy_from_str(s)))
    } else {
      Err(InvalidHexError::new())
    }
  }

  /// Validates and wraps an owned [`Utf8Bytes`] without copying.
  #[inline]
  pub fn try_from_utf8(value: Utf8Bytes) -> Result<Self, InvalidHexError> {
    if Self::is_valid_str(value.as_str()) {
      Ok(Self(value))
    } else {
      Err(InvalidHexError::new())
    }
  }

  /// Returns `true` if `s` has a `0x` prefix followed by 1 to 64 ASCII hexadecimal digits.
  #[inline]
  pub fn is_valid_str(s: &str) -> bool {
    let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) else {
      return false;
    };
    !hex.is_empty() && hex.len() <= 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())
  }

  /// Returns `true` if the stored string is valid `0x`-prefixed `uint256` hex.
  #[inline]
  pub fn is_valid(&self) -> bool {
    Self::is_valid_str(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Backend-assigned GRVT order identifier (128-bit hex string).
  OrderId
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Client-assigned order identifier (`metadata.client_order_id`).
  ClientOrderId
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// GRVT trade identifier (live wire format is hyphenated, for example `"236249667-1"`).
  TradeId
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Opaque Base64url-encoded pagination cursor returned in top-level `"next"`.
  Cursor
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Currency ticker symbol (for example, `"USDT"`, `"BTC"`, `"ETH"`).
  CurrencySymbol
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// GRVT vault identifier string.
  VaultId
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// `0x`-prefixed 32-byte hexadecimal value (`r`, `s` ECDSA coordinates and L1/L2 transaction
  /// hashes).
  HexBytes32
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl HexBytes32 {
  /// Validates and constructs a [`HexBytes32`] (`0x` followed by exactly 64 ASCII hex digits).
  #[inline]
  pub fn try_new(value: impl AsRef<str>) -> Result<Self, InvalidHexError> {
    let s = value.as_ref();
    if Self::is_valid_str(s) {
      Ok(Self(Utf8Bytes::copy_from_str(s)))
    } else {
      Err(InvalidHexError::new())
    }
  }

  /// Validates and wraps an owned [`Utf8Bytes`] without copying.
  #[inline]
  pub fn try_from_utf8(value: Utf8Bytes) -> Result<Self, InvalidHexError> {
    if Self::is_valid_str(value.as_str()) {
      Ok(Self(value))
    } else {
      Err(InvalidHexError::new())
    }
  }

  /// Returns `true` if `s` has a `0x` prefix followed by exactly 64 ASCII hexadecimal digits.
  #[inline]
  pub fn is_valid_str(s: &str) -> bool {
    let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) else {
      return false;
    };
    hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())
  }

  /// Returns `true` if the stored string is valid 32-byte `0x`-prefixed hex.
  #[inline]
  pub fn is_valid(&self) -> bool {
    Self::is_valid_str(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// `0x`-prefixed 20-byte EVM address (`signer`, `address`, `to_eth_address`, `builder`).
  EvmAddress
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl EvmAddress {
  /// Canonical zero EVM address literal (`0x0000000000000000000000000000000000000000`).
  pub const ZERO_STR: &'static str = "0x0000000000000000000000000000000000000000";

  /// Validates and constructs an [`EvmAddress`] (`0x` followed by exactly 40 ASCII hex digits).
  #[inline]
  pub fn try_new(value: impl AsRef<str>) -> Result<Self, InvalidEvmAddressError> {
    let s = value.as_ref();
    if Self::is_valid_str(s) {
      Ok(Self(Utf8Bytes::copy_from_str(s)))
    } else {
      Err(InvalidEvmAddressError::new())
    }
  }

  /// Validates and wraps an owned [`Utf8Bytes`] without copying.
  #[inline]
  pub fn try_from_utf8(value: Utf8Bytes) -> Result<Self, InvalidEvmAddressError> {
    if Self::is_valid_str(value.as_str()) {
      Ok(Self(value))
    } else {
      Err(InvalidEvmAddressError::new())
    }
  }

  /// Returns `true` if `s` has a `0x` prefix followed by exactly 40 ASCII hexadecimal digits.
  #[inline]
  pub fn is_valid_str(s: &str) -> bool {
    let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) else {
      return false;
    };
    hex.len() == 40 && hex.bytes().all(|b| b.is_ascii_hexdigit())
  }

  /// Returns `true` if `s` is one of GRVT's "no address / zero" sentinel values (`""`, `"0"`,
  /// `"0x0"`, or `0x0000...0000`).
  #[inline]
  pub fn is_zero_or_empty_str(s: &str) -> bool {
    if s.is_empty() || s == "0" {
      return true;
    }
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
      return !hex.is_empty() && hex.bytes().all(|b| b == b'0');
    }
    false
  }

  /// Returns `true` if the stored string is a valid 20-byte `0x`-prefixed EVM address.
  #[inline]
  pub fn is_valid(&self) -> bool {
    Self::is_valid_str(self.as_str())
  }

  /// Returns `true` if the stored address is empty or all-zero.
  #[inline]
  pub fn is_zero_or_empty(&self) -> bool {
    Self::is_zero_or_empty_str(self.as_str())
  }
}

/// Validated non-zero 20-byte EVM address (`0x` + 40 hex digits with at least one non-zero nibble).
///
/// Enforces GRVT's Builder Fee invariant at the type level: sentinel values (`""`, `"0"`,
/// `0x0000...0000`) are rejected so an [`Option<BuilderFeeSpec>`](crate::rest::trading::BuilderFeeSpec)
/// unambiguously selects `Order` (`None`) vs. `OrderWithBuilderFee` (`Some`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(skip)]
#[repr(transparent)]
pub struct NonZeroAddress(EvmAddress);

#[cfg(any(feature = "std", feature = "alloc"))]
impl NonZeroAddress {
  /// Validates and constructs a [`NonZeroAddress`] from a string-like input.
  #[inline]
  pub fn try_new(value: impl AsRef<str>) -> Result<Self, InvalidEvmAddressError> {
    let s = value.as_ref();
    if Self::is_valid_str(s) {
      Ok(Self(EvmAddress::new(Utf8Bytes::copy_from_str(s))))
    } else {
      Err(InvalidEvmAddressError::new())
    }
  }

  /// Validates and wraps an owned [`Utf8Bytes`] without copying.
  #[inline]
  pub fn try_from_utf8(value: Utf8Bytes) -> Result<Self, InvalidEvmAddressError> {
    if Self::is_valid_str(value.as_str()) {
      Ok(Self(EvmAddress::new(value)))
    } else {
      Err(InvalidEvmAddressError::new())
    }
  }

  /// Validates and wraps an existing [`EvmAddress`].
  #[inline]
  pub fn try_from_address(address: EvmAddress) -> Result<Self, InvalidEvmAddressError> {
    if Self::is_valid_str(address.as_str()) {
      Ok(Self(address))
    } else {
      Err(InvalidEvmAddressError::new())
    }
  }

  /// Returns `true` if `s` is a valid 20-byte `0x`-prefixed EVM address that is not all zeros.
  #[inline]
  pub fn is_valid_str(s: &str) -> bool {
    EvmAddress::is_valid_str(s) && !EvmAddress::is_zero_or_empty_str(s)
  }

  /// Borrows the underlying [`EvmAddress`].
  #[inline]
  pub const fn as_address(&self) -> &EvmAddress {
    &self.0
  }

  /// Returns the underlying string slice.
  #[inline]
  pub fn as_str(&self) -> &str {
    self.0.as_str()
  }

  /// Consumes `self` and returns the inner [`EvmAddress`].
  #[inline]
  pub fn into_address(self) -> EvmAddress {
    self.0
  }

  /// Consumes `self` and returns the inner [`Utf8Bytes`].
  #[inline]
  pub fn into_inner(self) -> Utf8Bytes {
    self.0.into_inner()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl core::ops::Deref for NonZeroAddress {
  type Target = str;

  #[inline]
  fn deref(&self) -> &Self::Target {
    self.as_str()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl AsRef<str> for NonZeroAddress {
  #[inline]
  fn as_ref(&self) -> &str {
    self.as_str()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl core::borrow::Borrow<str> for NonZeroAddress {
  #[inline]
  fn borrow(&self) -> &str {
    self.as_str()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl fmt::Display for NonZeroAddress {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl FromStr for NonZeroAddress {
  type Err = InvalidEvmAddressError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, InvalidEvmAddressError> {
    Self::try_new(s)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TryFrom<&str> for NonZeroAddress {
  type Error = InvalidEvmAddressError;

  #[inline]
  fn try_from(s: &str) -> Result<Self, InvalidEvmAddressError> {
    Self::try_new(s)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TryFrom<EvmAddress> for NonZeroAddress {
  type Error = InvalidEvmAddressError;

  #[inline]
  fn try_from(address: EvmAddress) -> Result<Self, InvalidEvmAddressError> {
    Self::try_from_address(address)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<NonZeroAddress> for EvmAddress {
  #[inline]
  fn from(addr: NonZeroAddress) -> Self {
    addr.0
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for NonZeroAddress {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_str(self.as_str())
    }
  }

  impl<'de> Deserialize<'de> for NonZeroAddress {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct NonZeroAddressVisitor;

      impl Visitor<'_> for NonZeroAddressVisitor {
        type Value = NonZeroAddress;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a non-zero 20-byte 0x-prefixed EVM address string")
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          NonZeroAddress::try_new(value)
            .map_err(|_| E::custom(format_args!("invalid non-zero EVM address `{value}`")))
        }

        fn visit_string<E: DeError>(self, value: std::string::String) -> Result<Self::Value, E> {
          NonZeroAddress::try_from_utf8(crate::utf8_from_string(value))
            .map_err(|_| E::custom("invalid non-zero EVM address"))
        }
      }

      deserializer.deserialize_string(NonZeroAddressVisitor)
    }
  }
};
