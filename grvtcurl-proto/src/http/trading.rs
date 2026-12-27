//! Authenticated GRVT Trade Data order submission, cancellation, dead-man's-switch, and order
//! query REST operations (`https://trades.grvt.io/full/v1/*`).

use grvtcurl_types::{
  PaginatedResult, ThinVec, Utf8Bytes,
  rest::trading::{
    AckResponse, CancelAllOrdersRequest, CancelOnDisconnectRequest, CancelOrderRequest,
    CreateOrderRequest, OpenOrdersRequest, Order, OrderHistoryRequest, OrderRequest,
  },
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{
    AuthRequirement, EncodedRequest, HttpOperation, decode_grvt_paginated, decode_grvt_result,
  },
  network::{EndpointHost, MAX_CANCEL_TTL_MS},
};

pub(crate) fn validate_create_order(request: &CreateOrderRequest) -> Result<(), EncodeError> {
  let order = request.order();
  if order.legs().is_empty() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "order requires at least one leg",
    )));
  }
  order.signature().validate_recovery_id()?;
  if order.has_builder() && order.builder_fee_spec().is_none() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "nonzero builder requires a valid builder fee",
    )));
  }
  Ok(())
}

pub(crate) fn validate_cancel_order(request: &CancelOrderRequest) -> Result<(), EncodeError> {
  if request.order_id().is_none() && request.client_order_id().is_none() {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "order_id or client_order_id is required",
    )));
  }
  if let Some(ttl) = request.time_to_live_ms()
    && ttl > MAX_CANCEL_TTL_MS
  {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "time_to_live_ms must not exceed 5000 ms",
    )));
  }
  Ok(())
}

/// `POST /full/v1/create_order` — submits an EIP-712 signed single-leg or multi-leg GRVT order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct CreateOrder {
  /// Signed order payload.
  request: CreateOrderRequest,
}

impl HttpOperation for CreateOrder {
  type Response = Order;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    validate_create_order(&self.request)?;
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/create_order"),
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

/// `POST /full/v1/cancel_order` — cancels a single order by `order_id` or `client_order_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct CancelOrder {
  /// Order cancellation payload.
  request: CancelOrderRequest,
}

impl HttpOperation for CancelOrder {
  type Response = AckResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    validate_cancel_order(&self.request)?;
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/cancel_order"),
      EncodedBody::Json(body),
      AuthRequirement::CookieSession,
      1,
      self.request.client_order_id().is_none(),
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

/// `POST /full/v1/cancel_all_orders` — cancels all open orders matching optional filters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct CancelAllOrders {
  /// Bulk cancel request parameters.
  request: CancelAllOrdersRequest,
}

impl HttpOperation for CancelAllOrders {
  type Response = AckResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/cancel_all_orders"),
      EncodedBody::Json(body),
      AuthRequirement::CookieSession,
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

/// `POST /full/v1/cancel_on_disconnect` — arms, refreshes, or disarms the dead-man's switch.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct CancelOnDisconnect {
  /// Dead-man's-switch countdown request.
  request: CancelOnDisconnectRequest,
}

impl HttpOperation for CancelOnDisconnect {
  type Response = AckResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/cancel_on_disconnect"),
      EncodedBody::Json(body),
      AuthRequirement::CookieSession,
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

/// `POST /full/v1/order` — looks up a single order by `order_id` or `client_order_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetOrder {
  /// Order lookup query.
  request: OrderRequest,
}

impl HttpOperation for GetOrder {
  type Response = Order;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.request.order_id().is_none() && self.request.client_order_id().is_none() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "order_id or client_order_id is required",
      )));
    }
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/order"),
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

/// `POST /full/v1/open_orders` — lists active open orders for a sub-account.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetOpenOrders {
  /// Open order filter query.
  request: OpenOrdersRequest,
}

impl HttpOperation for GetOpenOrders {
  type Response = ThinVec<Order>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/open_orders"),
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

/// `POST /full/v1/order_history` — cursor-paginated order history for a sub-account.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetOrderHistory {
  /// Historical order filter query.
  request: OrderHistoryRequest,
}

impl HttpOperation for GetOrderHistory {
  type Response = PaginatedResult<ThinVec<Order>>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::TradesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/order_history"),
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
