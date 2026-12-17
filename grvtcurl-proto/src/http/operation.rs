//! Transport-blind GRVT HTTP operation trait, encoded request envelope, and response decoders
//! built on `tidecurl_utils`.

#[cfg(any(feature = "std", feature = "alloc"))]
use grvtcurl_types::Utf8Bytes;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use grvtcurl_types::{ApiError, PaginatedResult, ResultEnvelope};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use serde::de::DeserializeOwned;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{EncodedBody, HttpMethod};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use tidecurl_utils::{
  HttpStatusError, JsonCodec,
  http::{is_success_status, trim_ascii_whitespace},
};
use vitrina::View;

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use crate::error::{ApiErrorResponse, DecodeError, EncodeError};
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::network::EndpointHost;

/// Authentication class required by a GRVT REST operation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum AuthRequirement {
  /// Public unauthenticated endpoint (`market-data.grvt.io` or `/auth/*` login bootstrap).
  #[view(str = "public")]
  Public,
  /// Requires active `Cookie: gravity=...` and `X-Grvt-Account-Id` headers (`trades.grvt.io`).
  #[view(str = "cookie-session")]
  CookieSession,
  /// Requires active `Cookie: gravity=...` + `X-Grvt-Account-Id` headers AND an EIP-712
  /// `Signature` embedded in the JSON request body (`create_order`, `transfer`, `withdrawal`,
  /// `vault_invest`/`vault_burn_tokens`/`vault_redeem`).
  #[view(str = "cookie-session-and-eip712")]
  CookieSessionAndEip712,
}

/// Transport-blind serialized GRVT HTTP request ready for transport dispatch.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EncodedRequest {
  /// Target logical GRVT host (`edge`, `market-data`, or `trades`).
  host: EndpointHost,
  /// HTTP method (GRVT `/full/v1/*` and `/auth/*` endpoints use `POST`).
  method: HttpMethod,
  /// Relative endpoint path (for example, `"/full/v1/ticker"`).
  #[view(get(const = false))]
  path: Utf8Bytes,
  /// Compact UTF-8 JSON request body.
  body: EncodedBody,
  /// Authentication requirements for this operation.
  auth: AuthRequirement,
  /// Weight charged against the pooled main-account sliding budget.
  weight: u32,
  /// Whether retrying on transport ambiguity is safe without deduplication.
  idempotent: bool,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl EncodedRequest {
  /// Returns `true` if the transport must attach `Cookie: gravity=...` and `X-Grvt-Account-Id`.
  #[inline]
  pub const fn requires_session_headers(&self) -> bool {
    matches!(
      self.auth,
      AuthRequirement::CookieSession | AuthRequirement::CookieSessionAndEip712
    )
  }

  /// Returns `true` if this request carries an EIP-712 signed payload.
  #[inline]
  pub const fn requires_eip712_signature(&self) -> bool {
    matches!(self.auth, AuthRequirement::CookieSessionAndEip712)
  }
}

/// Transport-blind GRVT REST operation encoding JSON `POST` requests and decoding responses
/// through a pluggable [`JsonCodec`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub trait HttpOperation {
  /// Strongly-typed response decoded on HTTP 2xx success.
  type Response;

  /// Validates invariants and encodes this operation into an [`EncodedRequest`].
  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError>;

  /// Decodes an HTTP response `(status, body)` into [`Self::Response`] or a structured
  /// [`DecodeError`].
  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError>;
}

/// Decodes a non-2xx GRVT HTTP error response into [`DecodeError::Api`] (when the body matches
/// `{"code": ..., "message": ..., "status": ...}`) or [`DecodeError::HttpStatus`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_grvt_error<C: JsonCodec>(status: u16, body: &[u8], codec: &C) -> DecodeError {
  let trimmed = trim_ascii_whitespace(body);
  if !trimmed.is_empty()
    && let Ok(api_err) = codec.decode_slice::<ApiError>(trimmed)
  {
    return DecodeError::Api(ApiErrorResponse::new(status, api_err));
  }
  DecodeError::HttpStatus(HttpStatusError::from_bytes(status, body))
}

/// Decodes a standard GRVT `{"result": T}` REST response, unwrapping `ResultEnvelope<T>` on HTTP
/// 2xx and mapping non-2xx responses via [`decode_grvt_error`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_grvt_result<C: JsonCodec, T: DeserializeOwned>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<T, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_grvt_error(status, body, codec));
  }
  let envelope: ResultEnvelope<T> = codec.decode_slice(body)?;
  Ok(envelope.into_result())
}

/// Decodes a cursor-paginated GRVT `{"result": T, "next"?: "..."}` REST response.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_grvt_paginated<C: JsonCodec, T: DeserializeOwned>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<PaginatedResult<T>, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_grvt_error(status, body, codec));
  }
  codec.decode_slice(body).map_err(DecodeError::from)
}
