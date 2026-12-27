//! Exact base-10 decimal seam for GRVT wire values.

use core::{
  fmt,
  ops::{Add, Neg, Sub},
  str::FromStr,
};

use packvec::Utf8Bytes;
use vitrina::View;

pub use crate::error::ParseDecimalError;

/// Exact base-10 decimal number serialized strictly as a JSON string on the wire.
///
/// GRVT encodes prices, quantities, funding rates, fees, balances, open interest, and PnL values
/// as base-10 decimal strings (up to 15 significant digits and scale 9 observed on live mainnet).
/// This transparent wrapper hides the underlying backend so the crate can swap decimal
/// implementations without changing the public API while preserving trailing fractional zeros for
/// lossless wire round-trips.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct Decimal(rust_decimal::Decimal);

impl Decimal {
  /// The additive identity (`0`).
  pub const ZERO: Self = Self(rust_decimal::Decimal::ZERO);

  /// The multiplicative identity (`1`).
  pub const ONE: Self = Self(rust_decimal::Decimal::ONE);

  /// The value `10`.
  pub const TEN: Self = Self(rust_decimal::Decimal::TEN);

  /// Constructs a `Decimal` from raw 96-bit mantissa parts, sign flag, and base-10 scale (`0..=28`).
  #[inline]
  pub const fn from_parts(lo: u32, mid: u32, hi: u32, negative: bool, scale: u32) -> Self {
    Self(rust_decimal::Decimal::from_parts(
      lo, mid, hi, negative, scale,
    ))
  }

  /// Parses an exact base-10 decimal string without silent precision rounding.
  #[inline]
  pub fn from_str_exact(s: &str) -> Result<Self, ParseDecimalError> {
    rust_decimal::Decimal::from_str_exact(s)
      .map(Self)
      .map_err(ParseDecimalError::new)
  }

  /// Constructs a `Decimal` from a scaled signed integer (`unscaled * 10^-decimals`).
  ///
  /// Returns `None` if `decimals > 28` or the value overflows 96-bit decimal precision.
  #[inline]
  pub fn from_scaled_i64(unscaled: i64, decimals: u8) -> Option<Self> {
    rust_decimal::Decimal::try_from_i128_with_scale(i128::from(unscaled), u32::from(decimals))
      .ok()
      .map(Self)
  }

  /// Constructs a `Decimal` from a scaled unsigned integer (`unscaled * 10^-decimals`).
  ///
  /// Returns `None` if `decimals > 28` or the value overflows 96-bit decimal precision.
  #[inline]
  pub fn from_scaled_u64(unscaled: u64, decimals: u8) -> Option<Self> {
    rust_decimal::Decimal::try_from_i128_with_scale(i128::from(unscaled), u32::from(decimals))
      .ok()
      .map(Self)
  }

  /// Returns `true` if the value is zero.
  #[inline]
  pub const fn is_zero(&self) -> bool {
    self.0.is_zero()
  }

  /// Returns `true` if the value is strictly less than zero.
  #[inline]
  pub const fn is_negative(&self) -> bool {
    self.0.is_sign_negative() && !self.0.is_zero()
  }

  /// Returns `true` if the value is strictly greater than zero.
  #[inline]
  pub const fn is_positive(&self) -> bool {
    self.0.is_sign_positive() && !self.0.is_zero()
  }

  /// Returns the number of fractional digits preserved by this value.
  #[inline]
  pub const fn scale(&self) -> u32 {
    self.0.scale()
  }

  /// Returns the absolute value of `self`.
  #[inline]
  pub fn abs(self) -> Self {
    Self(self.0.abs())
  }

  /// Strips trailing fractional zeros (for example, `"100.00"` becomes `"100"`).
  #[inline]
  pub fn normalize(self) -> Self {
    Self(self.0.normalize())
  }

  /// Checked addition, returning `None` on overflow.
  #[inline]
  pub fn checked_add(self, rhs: Self) -> Option<Self> {
    self.0.checked_add(rhs.0).map(Self)
  }

  /// Checked subtraction, returning `None` on overflow.
  #[inline]
  pub fn checked_sub(self, rhs: Self) -> Option<Self> {
    self.0.checked_sub(rhs.0).map(Self)
  }

  /// Checked multiplication, returning `None` on overflow.
  #[inline]
  pub fn checked_mul(self, rhs: Self) -> Option<Self> {
    self.0.checked_mul(rhs.0).map(Self)
  }

  /// Checked division, returning `None` on division by zero or overflow.
  #[inline]
  pub fn checked_div(self, rhs: Self) -> Option<Self> {
    self.0.checked_div(rhs.0).map(Self)
  }

  /// Computes `floor(self * 10^decimals)` as an unsigned 64-bit integer without floating-point
  /// rounding.
  ///
  /// Used for GRVT EIP-712 fixed-point scaling (`contractSize` at `base_decimals`, `limitPrice` at
  /// `9`, `numTokens` at `balance_decimals`, and `builderFee` at `4`). Returns `None` if `self` is
  /// negative or the scaled result overflows `u64`.
  #[inline]
  pub fn floor_scaled_u64(self, decimals: i32) -> Option<u64> {
    let norm = self.0.normalize();
    let mantissa = norm.mantissa();
    if mantissa < 0 {
      return None;
    }
    if mantissa == 0 {
      return Some(0);
    }
    let scale = i32::try_from(norm.scale()).ok()?;
    let shift = decimals.checked_sub(scale)?;
    if shift >= 0 {
      let exp = u32::try_from(shift).ok()?;
      let factor = 10_i128.checked_pow(exp)?;
      let scaled = mantissa.checked_mul(factor)?;
      u64::try_from(scaled).ok()
    } else {
      let neg_shift = shift.unsigned_abs();
      if neg_shift >= 39 {
        return Some(0);
      }
      let divisor = 10_i128.checked_pow(neg_shift)?;
      u64::try_from(mantissa / divisor).ok()
    }
  }

  /// Computes `floor(self * 10^decimals)` as an unsigned 32-bit integer without floating-point
  /// rounding.
  ///
  /// Used for GRVT `OrderWithBuilderFee.builderFee` (`decimals = 4`, centibeeps: `"0.001"` -> `10`,
  /// `"0.00015"` -> `1`).
  #[inline]
  pub fn floor_scaled_u32(self, decimals: i32) -> Option<u32> {
    self
      .floor_scaled_u64(decimals)
      .and_then(|v| u32::try_from(v).ok())
  }
}

impl fmt::Display for Decimal {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

impl FromStr for Decimal {
  type Err = ParseDecimalError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s)
  }
}

impl TryFrom<&str> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: &str) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s)
  }
}

impl TryFrom<Utf8Bytes> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: Utf8Bytes) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
impl TryFrom<std::string::String> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: std::string::String) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s.as_str())
  }
}

macro_rules! impl_from_int {
  ($($int:ty),* $(,)?) => {
    $(
      impl From<$int> for Decimal {
        #[inline]
        fn from(value: $int) -> Self {
          Self(rust_decimal::Decimal::from(value))
        }
      }
    )*
  };
}

impl_from_int!(u8, u16, u32, u64, i8, i16, i32, i64);

impl Neg for Decimal {
  type Output = Self;

  #[inline]
  fn neg(self) -> Self::Output {
    Self(-self.0)
  }
}

impl Add for Decimal {
  type Output = Self;

  #[inline]
  fn add(self, rhs: Self) -> Self::Output {
    Self(self.0 + rhs.0)
  }
}

impl Sub for Decimal {
  type Output = Self;

  #[inline]
  fn sub(self, rhs: Self) -> Self::Output {
    Self(self.0 - rhs.0)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error, Visitor},
  };

  impl Serialize for Decimal {
    #[inline]
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
      S: Serializer,
    {
      rust_decimal::serde::str::serialize(&self.0, serializer)
    }
  }

  impl<'de> Deserialize<'de> for Decimal {
    #[inline]
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
      D: Deserializer<'de>,
    {
      struct ExactDecimal;

      impl Visitor<'_> for ExactDecimal {
        type Value = Decimal;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("an exactly representable decimal string")
        }

        fn visit_str<E: Error>(self, value: &str) -> Result<Decimal, E> {
          Decimal::from_str_exact(value).map_err(E::custom)
        }
      }

      deserializer.deserialize_str(ExactDecimal)
    }
  }
};
