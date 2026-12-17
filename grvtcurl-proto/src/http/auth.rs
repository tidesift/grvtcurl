//! Edge authentication REST operations (`POST /auth/api_key/login`, `POST /auth/wallet/login`).

use grvtcurl_types::{
  Empty, Utf8Bytes,
  rest::auth::{ApiKeyLoginRequest, WalletLoginRequest},
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, http::is_success_status};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_grvt_error},
  network::EndpointHost,
};

/// `POST /auth/api_key/login` on `edge.grvt.io` — exchanges a GRVT API key for a `gravity`
/// session cookie and `X-Grvt-Account-Id` response header (parsed via
/// [`crate::auth::parse_session_headers`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct ApiKeyLogin {
  /// Redacted API key login payload.
  request: ApiKeyLoginRequest,
}

impl HttpOperation for ApiKeyLogin {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.request.api_key().trim().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "api_key must not be empty",
      )));
    }
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::EdgeRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/auth/api_key/login"),
      EncodedBody::Json(body),
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    if !is_success_status(status) {
      return Err(decode_grvt_error(status, body, codec));
    }
    Ok(Empty)
  }
}

/// `POST /auth/wallet/login` on `edge.grvt.io` — authenticates via an EIP-712 `WalletLogin`
/// signature and yields a `gravity` session cookie plus `X-Grvt-Account-Id` response header.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WalletLogin {
  /// EIP-712 signed wallet login payload.
  request: WalletLoginRequest,
}

impl HttpOperation for WalletLogin {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    self.request.signature().validate_recovery_id()?;
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::EdgeRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/auth/wallet/login"),
      EncodedBody::Json(body),
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    if !is_success_status(status) {
      return Err(decode_grvt_error(status, body, codec));
    }
    Ok(Empty)
  }
}
