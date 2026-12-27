//! Authenticated GRVT Trade Data positions, fills, funding payments, account summaries, and
//! leverage/risk configuration REST operations (`https://trades.grvt.io/full/v1/*`).

use grvtcurl_types::{
  Empty, PaginatedResult, ResultEnvelope, ThinVec, Utf8Bytes,
  rest::account::{
    AggregatedAccountSummary, Fill, FillHistoryRequest, FundingAccountSummary, FundingPayment,
    FundingPaymentHistoryRequest, GetAllInitialLeverageRequest, InitialLeverageResult, Position,
    PositionsRequest, SetDeriskMmRatioRequest, SetInitialLeverageRequest,
    SetInitialLeverageResponse, SubAccountHistoryRequest, SubAccountSummary,
    SubAccountSummaryRequest,
  },
};
use serde::Deserialize;
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, http::is_success_status};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{
    AuthRequirement, EncodedRequest, HttpOperation, decode_grvt_error, decode_grvt_paginated,
    decode_grvt_result,
  },
  network::EndpointHost,
};

/// `POST /full/v1/positions` — fetches open derivative positions for a trading sub-account.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetPositions {
  /// Positions filter request.
  request: PositionsRequest,
}

impl HttpOperation for GetPositions {
  type Response = ThinVec<Position>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/positions"),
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

/// `POST /full/v1/fill_history` — cursor-paginated private trade fill history.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetFillHistory {
  /// Fill history query parameters.
  request: FillHistoryRequest,
}

impl HttpOperation for GetFillHistory {
  type Response = PaginatedResult<ThinVec<Fill>>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/fill_history"),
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

/// `POST /full/v1/funding_payment_history` — cursor-paginated perpetual funding payment history.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetFundingPaymentHistory {
  /// Funding payment history query parameters.
  request: FundingPaymentHistoryRequest,
}

impl HttpOperation for GetFundingPaymentHistory {
  type Response = PaginatedResult<ThinVec<FundingPayment>>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/funding_payment_history"),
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

/// `POST /full/v1/account_summary` — fetches margin, equity, balances, and positions for one
/// trading sub-account.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetSubAccountSummary {
  /// Target sub-account request.
  request: SubAccountSummaryRequest,
}

impl HttpOperation for GetSubAccountSummary {
  type Response = SubAccountSummary;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/account_summary"),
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

/// `POST /full/v1/account_history` — cursor-paginated historical sub-account equity snapshots.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetSubAccountHistory {
  /// Historical sub-account query parameters.
  request: SubAccountHistoryRequest,
}

impl HttpOperation for GetSubAccountHistory {
  type Response = PaginatedResult<ThinVec<SubAccountSummary>>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/account_history"),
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

/// `POST /full/v1/funding_account_summary` — fetches the main funding account equity, spot
/// balances, and vault investments.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetFundingAccountSummary;

impl HttpOperation for GetFundingAccountSummary {
  type Response = FundingAccountSummary;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&Empty)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/funding_account_summary"),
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

/// `POST /full/v1/aggregated_account_summary` — fetches combined equity across the main funding
/// account, all trading sub-accounts, and vault LP shares.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetAggregatedAccountSummary;

impl HttpOperation for GetAggregatedAccountSummary {
  type Response = AggregatedAccountSummary;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&Empty)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/aggregated_account_summary"),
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

/// `POST /full/v1/set_derisk_mm_ratio` — configures a sub-account's de-risk to maintenance margin
/// ratio.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct SetDeriskMmRatio {
  /// Target sub-account and de-risk margin ratio.
  request: SetDeriskMmRatioRequest,
}

impl HttpOperation for SetDeriskMmRatio {
  type Response = grvtcurl_types::rest::trading::AckResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.ratio().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "ratio must be positive",
      )));
    }
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/set_derisk_mm_ratio"),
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

#[derive(Deserialize)]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
struct InitialLeverageEnvelope {
  #[serde(alias = "result")]
  results: ThinVec<InitialLeverageResult>,
}

/// `POST /full/v1/get_all_initial_leverage` — fetches configured initial leverage settings across
/// all instruments for a sub-account.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetAllInitialLeverage {
  /// Target sub-account query.
  request: GetAllInitialLeverageRequest,
}

impl HttpOperation for GetAllInitialLeverage {
  type Response = ThinVec<InitialLeverageResult>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/get_all_initial_leverage"),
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
    if !is_success_status(status) {
      return Err(decode_grvt_error(status, body, codec));
    }
    let envelope: InitialLeverageEnvelope = codec.decode_slice(body)?;
    Ok(envelope.results)
  }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SetInitialLeverageEnvelope {
  Direct(SetInitialLeverageResponse),
  Wrapped(ResultEnvelope<SetInitialLeverageResponse>),
}

/// `POST /full/v1/set_initial_leverage` — updates initial leverage for a sub-account and
/// instrument.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct SetInitialLeverage {
  /// Sub-account, instrument, and desired leverage.
  request: SetInitialLeverageRequest,
}

impl HttpOperation for SetInitialLeverage {
  type Response = SetInitialLeverageResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.request.leverage().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "leverage must be positive",
      )));
    }
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/set_initial_leverage"),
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
    if !is_success_status(status) {
      return Err(decode_grvt_error(status, body, codec));
    }
    match codec.decode_slice(body)? {
      SetInitialLeverageEnvelope::Direct(response) => Ok(response),
      SetInitialLeverageEnvelope::Wrapped(envelope) => Ok(envelope.into_result()),
    }
  }
}
