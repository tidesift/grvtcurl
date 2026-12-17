//! Protocol encoding, decoding, signing, cookie-session, endpoint validation, and WebSocket errors
//! for GRVT Exchange.

#[cfg(any(feature = "std", feature = "alloc"))]
use grvtcurl_types::{ApiError, ErrorCode, Utf8Bytes, ws::WsJsonRpcError};
use grvtcurl_types::{
  InvalidBuilderFeeError, InvalidEvmAddressError, InvalidHexError, InvalidSignatureRecoveryError,
};
use thiserror::Error;
use tidecurl_utils::EndpointUrlError;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::HttpStatusError;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use tidecurl_utils::JsonError;
use vitrina::View;

/// Identifies which GRVT endpoint URL field failed RFC 3986 validation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum EndpointUrlField {
  /// Edge authentication REST base URL.
  #[view(str = "edge_rest_url")]
  EdgeRest,
  /// Public Market Data REST base URL.
  #[view(str = "market_data_rest_url")]
  MarketDataRest,
  /// Authenticated Trade Data REST base URL.
  #[view(str = "trades_rest_url")]
  TradesRest,
  /// Public Market Data `/ws/full` WebSocket URL.
  #[view(str = "market_data_ws_url")]
  MarketDataWs,
  /// Authenticated Trade Data `/ws/full` WebSocket URL.
  #[view(str = "trades_ws_url")]
  TradesWs,
  /// Compact public Market Data `/ws/lite` WebSocket URL.
  #[view(str = "market_data_lite_ws_url")]
  MarketDataLiteWs,
  /// Compact authenticated Trade Data `/ws/lite` WebSocket URL.
  #[view(str = "trades_lite_ws_url")]
  TradesLiteWs,
}

impl core::fmt::Display for EndpointUrlField {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Invalid GRVT endpoint URL configuration override.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid {field}: {reason}")]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EndpointConfigError {
  /// Endpoint field that failed validation.
  field: EndpointUrlField,
  /// Underlying strict RFC 3986 validation failure.
  #[source]
  reason: EndpointUrlError,
}

/// Structured GRVT non-2xx API error response (`{"code": 1000, "message": "...", "status": 401}`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("HTTP {status}: {error}")]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct ApiErrorResponse {
  /// Raw HTTP status code returned by the gateway.
  status: u16,
  /// Structured GRVT error payload.
  #[source]
  #[view(get(const = false))]
  error: ApiError,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl ApiErrorResponse {
  /// Returns the numeric GRVT [`ErrorCode`].
  #[inline]
  pub const fn code(&self) -> ErrorCode {
    self.error.code()
  }

  /// Returns the server error diagnostic message.
  #[inline]
  pub fn message(&self) -> &str {
    self.error.message()
  }

  /// Returns `true` if this error signals pooled account rate limiting (`1006` or HTTP `429`).
  #[inline]
  pub const fn is_rate_limit(&self) -> bool {
    self.status == 429 || self.error.code().is_rate_limit()
  }

  /// Returns `true` if this error signals authentication, authorization, or IP whitelist failure.
  #[inline]
  pub const fn is_auth_error(&self) -> bool {
    self.status == 401 || self.status == 403 || self.error.code().is_auth_error()
  }
}

/// Error returned while validating or encoding a GRVT REST request.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum EncodeError {
  /// JSON serialization failed.
  #[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[error("json encode error: {0}")]
  Json(#[from] JsonError),
  /// ECDSA signature recovery byte `v` was neither `27` nor `28`.
  #[error("{0}")]
  InvalidSignatureRecovery(#[from] InvalidSignatureRecoveryError),
  /// EVM address failed 20-byte `0x` hex syntax validation.
  #[error("{0}")]
  InvalidEvmAddress(#[from] InvalidEvmAddressError),
  /// Hex identifier failed `0x` syntax validation.
  #[error("{0}")]
  InvalidHex(#[from] InvalidHexError),
  /// Builder fee rate was negative or overflowed `u32` centibeeps.
  #[error("{0}")]
  InvalidBuilderFee(#[from] InvalidBuilderFeeError),
  /// Request parameter violated a GRVT protocol invariant.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("invalid request parameter: {0}")]
  InvalidParameter(Utf8Bytes),
}

/// Error returned while decoding a GRVT REST response or login session headers.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum DecodeError {
  /// JSON deserialization failed.
  #[cfg(feature = "serde")]
  #[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
  #[error("json decode error: {0}")]
  Json(#[from] JsonError),
  /// Structured GRVT API error response.
  #[error("{0}")]
  Api(#[from] ApiErrorResponse),
  /// Non-2xx HTTP status with an unstructured response body.
  #[error("{0}")]
  HttpStatus(#[from] HttpStatusError),
  /// Expected `Set-Cookie: gravity=...` or `X-Grvt-Account-Id` header missing or malformed.
  #[error("missing or malformed session header: {0}")]
  MissingSessionHeader(Utf8Bytes),
  /// Expected UTF-8 frame contained invalid bytes.
  #[error("invalid UTF-8 payload: {0}")]
  InvalidUtf8(Utf8Bytes),
}

/// Error returned by the zero-crypto GRVT EIP-712 signing boundary.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum SigningError {
  /// ECDSA signature recovery byte `v` was neither `27` nor `28`.
  #[error("{0}")]
  InvalidRecoveryId(#[from] InvalidSignatureRecoveryError),
  /// EVM address failed validation.
  #[error("{0}")]
  InvalidEvmAddress(#[from] InvalidEvmAddressError),
  /// `0x` hex field failed validation.
  #[error("{0}")]
  InvalidHex(#[from] InvalidHexError),
  /// Builder fee rate failed centibeep validation.
  #[error("{0}")]
  InvalidBuilderFee(#[from] InvalidBuilderFeeError),
  /// `WalletLogin` expiration exceeded GRVT's 5-minute maximum horizon or was in the past.
  #[error("wallet login expiration must be within 0..=5 minutes ahead of current time")]
  ExpirationWindowExceeded,
  /// Fixed-point decimal scaling (`contractSize`, `limitPrice`, or `numTokens`) was negative or
  /// overflowed `u64`.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("fixed-point EIP-712 scaling failed for {0}")]
  ScalingOverflow(Utf8Bytes),
  /// External cryptographic signer callback returned an error.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("signer failed: {0}")]
  SignerFailed(Utf8Bytes),
}

/// Error returned while driving `WsSession`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsProtocolError {
  /// Outbound JSON-RPC 2.0 frame could not be encoded.
  #[error("ws encode error: {0}")]
  Encode(#[from] EncodeError),
  /// Inbound WebSocket frame could not be decoded.
  #[error("ws decode error: {0}")]
  Decode(#[from] DecodeError),
  /// Server returned a JSON-RPC 2.0 error object.
  #[error("ws json-rpc error: {0:?}")]
  JsonRpc(WsJsonRpcError),
}
