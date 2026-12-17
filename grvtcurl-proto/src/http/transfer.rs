//! Authenticated GRVT Trade Data deposit, internal transfer, and L1/L2 withdrawal REST operations
//! (`https://trades.grvt.io/full/v1/*`).

use grvtcurl_types::{
  PaginatedResult, ThinVec, Utf8Bytes,
  rest::transfer::{
    DepositHistoryRequest, DepositRecord, TransferHistoryRequest, TransferRecord, TransferRequest,
    TransferResponse, WithdrawalHistoryRequest, WithdrawalRecord, WithdrawalRequest,
    WithdrawalResponse,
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

/// `POST /full/v1/transfer` — submits an EIP-712 signed internal transfer between main/sub
/// accounts.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct Transfer {
  /// EIP-712 signed internal transfer request.
  request: TransferRequest,
}

impl HttpOperation for Transfer {
  type Response = TransferResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.num_tokens().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "num_tokens must be positive",
      )));
    }
    self.request.signature().validate_recovery_id()?;
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/transfer"),
      EncodedBody::Json(body),
      AuthRequirement::CookieSessionAndEip712,
      1,
      false,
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

/// `POST /full/v1/transfer_history` — cursor-paginated internal transfer history.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetTransferHistory {
  /// Transfer history query parameters.
  request: TransferHistoryRequest,
}

impl HttpOperation for GetTransferHistory {
  type Response = PaginatedResult<ThinVec<TransferRecord>>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/transfer_history"),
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

/// `POST /full/v1/deposit_history` — cursor-paginated L1/L2 deposit history.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetDepositHistory {
  /// Deposit history query parameters.
  request: DepositHistoryRequest,
}

impl HttpOperation for GetDepositHistory {
  type Response = PaginatedResult<ThinVec<DepositRecord>>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/deposit_history"),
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

/// `POST /full/v1/withdrawal` — submits an EIP-712 signed L1 Ethereum withdrawal.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct Withdraw {
  /// EIP-712 signed withdrawal request.
  request: WithdrawalRequest,
}

impl HttpOperation for Withdraw {
  type Response = WithdrawalResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.num_tokens().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "num_tokens must be positive",
      )));
    }
    self.request.signature().validate_recovery_id()?;
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/withdrawal"),
      EncodedBody::Json(body),
      AuthRequirement::CookieSessionAndEip712,
      1,
      false,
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

/// `POST /full/v1/withdrawal_history` — cursor-paginated L1/L2 withdrawal history.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetWithdrawalHistory {
  /// Withdrawal history query parameters.
  request: WithdrawalHistoryRequest,
}

impl HttpOperation for GetWithdrawalHistory {
  type Response = PaginatedResult<ThinVec<WithdrawalRecord>>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/withdrawal_history"),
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
