//! Authenticated GRVT Vault investment, burn, redemption, queue, and manager history REST
//! operations (`https://trades.grvt.io/full/v1/vault_*`).

use grvtcurl_types::{
  PaginatedResult, ThinVec, Utf8Bytes,
  rest::{
    trading::AckResponse,
    vault::{
      VaultInvestorSummary, VaultInvestorSummaryRequest, VaultManagerInvestorHistoryItem,
      VaultManagerInvestorHistoryRequest, VaultRedemptionQueueItem, VaultRequest,
      VaultViewRedemptionQueueRequest,
    },
  },
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{
    AuthRequirement, EncodedRequest, HttpOperation, decode_grvt_paginated, decode_grvt_result,
  },
  network::EndpointHost,
};

/// Mutating GRVT Vault action (`POST /full/v1/vault_invest`, `vault_burn_tokens`, `vault_redeem`,
/// or `vault_redeem_cancel`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct SubmitVaultAction {
  /// Discriminated vault mutation request.
  request: VaultRequest,
}

impl HttpOperation for SubmitVaultAction {
  type Response = AckResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let path = Utf8Bytes::from_static(self.request.endpoint_path());
    let (body, auth, idempotent) = match &self.request {
      VaultRequest::Invest(req) => {
        if !req.num_tokens().is_positive() {
          return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
            "num_tokens must be positive",
          )));
        }
        req.signature().validate_recovery_id()?;
        (
          codec.encode_vec(req)?,
          AuthRequirement::CookieSessionAndEip712,
          false,
        )
      }
      VaultRequest::BurnTokens(req) => {
        if !req.num_tokens().is_positive() {
          return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
            "num_tokens must be positive",
          )));
        }
        req.signature().validate_recovery_id()?;
        (
          codec.encode_vec(req)?,
          AuthRequirement::CookieSessionAndEip712,
          false,
        )
      }
      VaultRequest::Redeem(req) => {
        if !req.num_tokens().is_positive() {
          return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
            "num_tokens must be positive",
          )));
        }
        req.signature().validate_recovery_id()?;
        (
          codec.encode_vec(req)?,
          AuthRequirement::CookieSessionAndEip712,
          false,
        )
      }
      VaultRequest::RedeemCancel(req) => (
        codec.encode_vec(req)?,
        AuthRequirement::CookieSession,
        false,
      ),
      _ => {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "unsupported vault action variant",
        )));
      }
    };
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      path,
      EncodedBody::Json(body),
      auth,
      1,
      idempotent,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_grvt_result(status, body, codec)
  }
}

/// `POST /full/v1/vault_investor_summary` — fetches an investor's LP share holdings and PnL in a
/// vault.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetVaultInvestorSummary {
  /// Investor and vault query.
  request: VaultInvestorSummaryRequest,
}

impl HttpOperation for GetVaultInvestorSummary {
  type Response = VaultInvestorSummary;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/vault_investor_summary"),
      EncodedBody::Json(body),
      AuthRequirement::CookieSession,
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
    decode_grvt_result(status, body, codec)
  }
}

/// `POST /full/v1/vault_view_redemption_queue` — fetches pending redemption entries for a vault.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetVaultRedemptionQueue {
  /// Redemption queue filter query.
  request: VaultViewRedemptionQueueRequest,
}

impl HttpOperation for GetVaultRedemptionQueue {
  type Response = ThinVec<VaultRedemptionQueueItem>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/vault_view_redemption_queue"),
      EncodedBody::Json(body),
      AuthRequirement::CookieSession,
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
    decode_grvt_result(status, body, codec)
  }
}

/// `POST /full/v1/vault_manager_investor_history` — cursor-paginated vault investor activity log.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetVaultManagerInvestorHistory {
  /// Vault manager investor history query.
  request: VaultManagerInvestorHistoryRequest,
}

impl HttpOperation for GetVaultManagerInvestorHistory {
  type Response = PaginatedResult<ThinVec<VaultManagerInvestorHistoryItem>>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/vault_manager_investor_history"),
      EncodedBody::Json(body),
      AuthRequirement::CookieSession,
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
    decode_grvt_paginated(status, body, codec)
  }
}
