//! Public Market Data REST operations (`https://market-data.grvt.io/full/v1/*`).

use grvtcurl_types::{
  Empty, PaginatedResult, ThinVec, Utf8Bytes,
  rest::market::{
    AllInstrumentsRequest, Currency, FundingRate, FundingRateRequest, Instrument,
    InstrumentRequest, InstrumentsRequest, Kline, KlineRequest, MiniTicker, MiniTickerRequest,
    OrderBook, OrderBookRequest, PublicTrade, Ticker, TickerRequest, TradeHistoryRequest,
    TradesRequest,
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

/// `POST /full/v1/currency` — lists supported GRVT settlement and collateral currencies (`id` and
/// `balance_decimals`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetCurrencies;

impl HttpOperation for GetCurrencies {
  type Response = ThinVec<Currency>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&Empty)?;
    Ok(EncodedRequest::new(
      EndpointHost::MarketDataRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/currency"),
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
    decode_grvt_result(status, body, codec)
  }
}

/// `POST /full/v1/all_instruments` — fetches all listed GRVT instruments.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetAllInstruments {
  /// Filter payload (`is_active`).
  request: AllInstrumentsRequest,
}

impl HttpOperation for GetAllInstruments {
  type Response = ThinVec<Instrument>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::MarketDataRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/all_instruments"),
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
    decode_grvt_result(status, body, codec)
  }
}

/// `POST /full/v1/instruments` — fetches filtered GRVT instruments.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetInstruments {
  /// Multi-criteria instrument filter payload.
  request: InstrumentsRequest,
}

impl HttpOperation for GetInstruments {
  type Response = ThinVec<Instrument>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::MarketDataRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/instruments"),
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
    decode_grvt_result(status, body, codec)
  }
}

/// `POST /full/v1/instrument` — fetches metadata for a single instrument.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetInstrument {
  /// Target instrument query.
  request: InstrumentRequest,
}

impl HttpOperation for GetInstrument {
  type Response = Instrument;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::MarketDataRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/instrument"),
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
    decode_grvt_result(status, body, codec)
  }
}

/// `POST /full/v1/mini` — fetches a lightweight BBO + mark/index mini-ticker.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetMiniTicker {
  /// Target instrument query.
  request: MiniTickerRequest,
}

impl HttpOperation for GetMiniTicker {
  type Response = MiniTicker;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::MarketDataRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/mini"),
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
    decode_grvt_result(status, body, codec)
  }
}

/// `POST /full/v1/ticker` — fetches a full 28-field market ticker.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetTicker {
  /// Target instrument query.
  request: TickerRequest,
}

impl HttpOperation for GetTicker {
  type Response = Ticker;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::MarketDataRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/ticker"),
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
    decode_grvt_result(status, body, codec)
  }
}

/// `POST /full/v1/book` — fetches an L2 order book snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetOrderBook {
  /// Target instrument and depth limit.
  request: OrderBookRequest,
}

impl HttpOperation for GetOrderBook {
  type Response = OrderBook;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.request.depth() == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "depth must be greater than zero",
      )));
    }
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::MarketDataRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/book"),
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
    decode_grvt_result(status, body, codec)
  }
}

/// `POST /full/v1/trade` — fetches recent public trades for an instrument.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetTrades {
  /// Target instrument and count limit.
  request: TradesRequest,
}

impl HttpOperation for GetTrades {
  type Response = ThinVec<PublicTrade>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.request.limit() == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "limit must be greater than zero",
      )));
    }
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::MarketDataRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/trade"),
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
    decode_grvt_result(status, body, codec)
  }
}

/// `POST /full/v1/trade_history` — fetches cursor-paginated historical public trades.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetTradeHistory {
  /// Time-bounded paginated trade query.
  request: TradeHistoryRequest,
}

impl HttpOperation for GetTradeHistory {
  type Response = PaginatedResult<ThinVec<PublicTrade>>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::MarketDataRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/trade_history"),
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
    decode_grvt_paginated(status, body, codec)
  }
}

/// `POST /full/v1/kline` — fetches cursor-paginated OHLCV candlestick bars.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetKlines {
  /// Candlestick query parameters.
  request: KlineRequest,
}

impl HttpOperation for GetKlines {
  type Response = PaginatedResult<ThinVec<Kline>>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::MarketDataRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/kline"),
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
    decode_grvt_paginated(status, body, codec)
  }
}

/// `POST /full/v1/funding` — fetches cursor-paginated historical funding rates.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetFundingRate {
  /// Historical funding rate query parameters.
  request: FundingRateRequest,
}

impl HttpOperation for GetFundingRate {
  type Response = PaginatedResult<ThinVec<FundingRate>>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let body = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      EndpointHost::MarketDataRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/full/v1/funding"),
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
    decode_grvt_paginated(status, body, codec)
  }
}
