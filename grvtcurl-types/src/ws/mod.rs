//! WebSocket JSON-RPC 2.0 request, subscription, acknowledgement, and push stream models for
//! `wss://market-data.grvt.io/ws/full` and `wss://trades.grvt.io/ws/full`.

use core::{fmt, str::FromStr};
use std::boxed::Box;

use packvec::{ThinVec, Utf8Bytes, format_utf8bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

pub use crate::enums::{WsMethod, WsStream};
use crate::{
  enums::{KlineInterval, KlineType},
  error::ErrorCode,
  ids::{InstrumentName, SequenceNumber, SubAccountId},
  rest::{
    account::{Fill, Position},
    market::{Kline, MiniTicker, OrderBook, PublicTrade, Ticker},
    trading::{
      CancelAllOrdersRequest, CancelOnDisconnectRequest, CancelOrderRequest, CancelStatusFeed,
      CreateOrderRequest, Order, OrderStateFeed,
    },
    transfer::{DepositRecord, TransferRecord, WithdrawalRecord},
  },
};

#[cfg(feature = "serde")]
fn deserialize_trade_result<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
  D: serde::Deserializer<'de>,
  T: Deserialize<'de>,
{
  #[derive(Deserialize)]
  #[serde(untagged)]
  enum DirectOrWrapped<T> {
    Direct(T),
    Wrapped(crate::ResultEnvelope<T>),
  }

  Ok(
    Option::<DirectOrWrapped<T>>::deserialize(deserializer)?.map(|result| match result {
      DirectOrWrapped::Direct(value) => value,
      DirectOrWrapped::Wrapped(envelope) => envelope.into_result(),
    }),
  )
}

/// JSON-RPC 2.0 request / response correlation identifier (`u64`).
///
/// Serializes canonically as a JSON unsigned integer (`1`) and deserializes both unsigned integers
/// (`1`) and decimal numeric strings (`"1"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct WsJsonRpcId(u64);

impl WsJsonRpcId {
  /// Creates a [`WsJsonRpcId`] from a raw `u64`.
  #[inline]
  pub const fn new(id: u64) -> Self {
    Self(id)
  }

  /// Returns the raw numeric request identifier.
  #[inline]
  pub const fn get(self) -> u64 {
    self.0
  }
}

impl From<u64> for WsJsonRpcId {
  #[inline]
  fn from(id: u64) -> Self {
    Self(id)
  }
}

impl From<WsJsonRpcId> for u64 {
  #[inline]
  fn from(id: WsJsonRpcId) -> Self {
    id.0
  }
}

impl fmt::Display for WsJsonRpcId {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for WsJsonRpcId {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u64>().map(Self)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for WsJsonRpcId {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_u64(self.0)
    }
  }

  impl<'de> Deserialize<'de> for WsJsonRpcId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct RpcIdVisitor;

      impl Visitor<'_> for RpcIdVisitor {
        type Value = WsJsonRpcId;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a u64 JSON-RPC id or decimal numeric string")
        }

        fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
          Ok(WsJsonRpcId(value))
        }

        fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
          u64::try_from(value)
            .map(WsJsonRpcId)
            .map_err(|_| E::custom(format_args!("negative JSON-RPC id `{value}`")))
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          value
            .parse::<u64>()
            .map(WsJsonRpcId)
            .map_err(|_| E::custom(format_args!("invalid numeric JSON-RPC id string `{value}`")))
        }
      }

      deserializer.deserialize_any(RpcIdVisitor)
    }
  }
};

/// Selector parameters for `v1.mini.s`, `v1.mini.d`, `v1.ticker.s`, `v1.ticker.d`, and `v1.book.d`
/// (`"{instrument}@{rate_ms}"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsRateSelector {
  /// Target instrument name (for example, `"BTC_USDT_Perp"`).
  instrument: InstrumentName,
  /// Push cadence in milliseconds (for example, `500` or `50`).
  rate_ms: u32,
}

/// Selector parameters for `v1.book.s` (`"{instrument}@{rate_ms}-{depth}"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsBookSnapshotSelector {
  /// Target instrument name.
  instrument: InstrumentName,
  /// Push cadence in milliseconds.
  rate_ms: u32,
  /// Order book depth per side (for example, `10`, `50`, `100`, `500`).
  depth: u32,
}

/// Selector parameters for `v1.trade` (`"{instrument}@{limit}"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsTradeSelector {
  /// Target instrument name.
  instrument: InstrumentName,
  /// Initial snapshot trade count limit.
  limit: u32,
}

/// Selector parameters for `v1.candle` (`"{instrument}@{interval}-{type}"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsCandleSelector {
  /// Target instrument name.
  instrument: InstrumentName,
  /// Candlestick interval (`CI_1_M`..`CI_4_W`).
  interval: KlineInterval,
  /// Candlestick price series (`TRADE`, `MARK`, `INDEX`, `MID`).
  kline_type: KlineType,
}

/// Selector parameters for private sub-account streams `v1.order`, `v1.state`, `v1.cancel`,
/// `v1.position`, and `v1.fill` (`"{sub_account_id}"` or `"{sub_account_id}-{instrument}"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct WsSubAccountSelector {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Optional instrument filter.
  #[view(option, default(value = None))]
  instrument: Option<InstrumentName>,
}

/// Typed GRVT WebSocket subscription selector builder covering all 16 public and private channels.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsSelector {
  /// `{instrument}@{rate_ms}` (`v1.mini.s`, `v1.mini.d`, `v1.ticker.s`, `v1.ticker.d`, `v1.book.d`).
  Rate(WsRateSelector),
  /// `{instrument}@{rate_ms}-{depth}` (`v1.book.s`).
  BookSnapshot(WsBookSnapshotSelector),
  /// `{instrument}@{limit}` (`v1.trade`).
  Trade(WsTradeSelector),
  /// `{instrument}@{interval}-{type}` (`v1.candle`).
  Candle(WsCandleSelector),
  /// `{sub_account_id}` or `{sub_account_id}-{instrument}` (`v1.order`, `v1.state`, `v1.cancel`,
  /// `v1.position`, `v1.fill`).
  SubAccount(WsSubAccountSelector),
  /// Main funding account empty selector `""` (`v1.transfer`, `v1.deposit`, `v1.withdrawal`).
  MainAccount,
  /// Raw pre-formatted selector string for forward compatibility.
  Raw(Utf8Bytes),
}

impl WsSelector {
  /// Renders this selector into its canonical GRVT wire [`Utf8Bytes`] string.
  #[inline]
  pub fn to_utf8_bytes(&self) -> Utf8Bytes {
    match self {
      Self::Rate(s) => format_utf8bytes!("{}@{}", s.instrument().as_str(), s.rate_ms()),
      Self::BookSnapshot(s) => {
        format_utf8bytes!("{}@{}-{}", s.instrument().as_str(), s.rate_ms(), s.depth())
      }
      Self::Trade(s) => format_utf8bytes!("{}@{}", s.instrument().as_str(), s.limit()),
      Self::Candle(s) => format_utf8bytes!(
        "{}@{}-{}",
        s.instrument().as_str(),
        s.interval().as_str(),
        s.kline_type().as_str()
      ),
      Self::SubAccount(s) => match s.instrument() {
        Some(inst) => format_utf8bytes!("{}-{}", s.sub_account_id(), inst.as_str()),
        None => format_utf8bytes!("{}", s.sub_account_id()),
      },
      Self::MainAccount => Utf8Bytes::new(),
      Self::Raw(raw) => raw.clone(),
    }
  }
}

impl fmt::Display for WsSelector {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Rate(s) => write!(f, "{}@{}", s.instrument().as_str(), s.rate_ms()),
      Self::BookSnapshot(s) => {
        write!(
          f,
          "{}@{}-{}",
          s.instrument().as_str(),
          s.rate_ms(),
          s.depth()
        )
      }
      Self::Trade(s) => write!(f, "{}@{}", s.instrument().as_str(), s.limit()),
      Self::Candle(s) => write!(
        f,
        "{}@{}-{}",
        s.instrument().as_str(),
        s.interval().as_str(),
        s.kline_type().as_str()
      ),
      Self::SubAccount(s) => match s.instrument() {
        Some(inst) => write!(f, "{}-{}", s.sub_account_id(), inst.as_str()),
        None => write!(f, "{}", s.sub_account_id()),
      },
      Self::MainAccount => Ok(()),
      Self::Raw(raw) => f.write_str(raw.as_str()),
    }
  }
}

/// Subscription / unsubscription parameter object inside JSON-RPC `"subscribe"` and
/// `"unsubscribe"` requests.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsSubscribeParams {
  /// Target `v1.*` channel identifier.
  stream: WsStream,
  /// Rendered selector strings (for example, `["BTC_USDT_Perp@500"]`).
  #[view(get(const = false))]
  selectors: ThinVec<Utf8Bytes>,
  /// Optional flag requesting cluster-wide global sequence numbers (`useGlobalSequenceNumber`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "useGlobalSequenceNumber",
      default,
      skip_serializing_if = "Option::is_none"
    )
  )]
  use_global_sequence_number: Option<bool>,
}

impl WsSubscribeParams {
  /// Constructs a [`WsSubscribeParams`] from typed [`WsSelector`] values.
  #[cfg(target_has_atomic = "ptr")]
  #[cfg_attr(docsrs, doc(cfg(target_has_atomic = "ptr")))]
  #[inline]
  pub fn from_selectors(stream: WsStream, selectors: &[WsSelector]) -> Self {
    let rendered: ThinVec<Utf8Bytes> = selectors.iter().map(WsSelector::to_utf8_bytes).collect();
    Self::new(stream, rendered)
  }
}

/// Typed method/parameter payload inside a GRVT [`WsJsonRpcRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsJsonRpcParams {
  /// Subscribe to selectors on a stream (`method: "subscribe"`).
  Subscribe(WsSubscribeParams),
  /// Unsubscribe from selectors on a stream (`method: "unsubscribe"`).
  Unsubscribe(WsSubscribeParams),
  /// Submit a signed order over Trade WS (`method: "v1/create_order"`).
  CreateOrder(Box<CreateOrderRequest>),
  /// Cancel an order over Trade WS (`method: "v1/cancel_order"`).
  CancelOrder(CancelOrderRequest),
  /// Cancel all matching orders over Trade WS (`method: "v1/cancel_all_orders"`).
  CancelAllOrders(CancelAllOrdersRequest),
  /// Configure cancel-on-disconnect over Trade WS (`method: "v1/cancel_on_disconnect"`).
  CancelOnDisconnect(CancelOnDisconnectRequest),
}

impl WsJsonRpcParams {
  /// Returns the JSON-RPC `"method"` discriminant corresponding to this payload.
  #[inline]
  pub const fn method(&self) -> WsMethod {
    match self {
      Self::Subscribe(_) => WsMethod::Subscribe,
      Self::Unsubscribe(_) => WsMethod::Unsubscribe,
      Self::CreateOrder(_) => WsMethod::CreateOrder,
      Self::CancelOrder(_) => WsMethod::CancelOrder,
      Self::CancelAllOrders(_) => WsMethod::CancelAllOrders,
      Self::CancelOnDisconnect(_) => WsMethod::CancelOnDisconnect,
    }
  }
}

/// Client-to-server JSON-RPC 2.0 request frame sent on Market Data or Trade Data WebSockets.
///
/// Supports arbitrary JSON key ordering (including `params` before `method` and
/// `serde_json::from_value`) without weakening `strict-serde` checks.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsJsonRpcRequest {
  /// Client-chosen request correlation identifier.
  id: WsJsonRpcId,
  /// Method and parameter payload.
  params: WsJsonRpcParams,
}

impl WsJsonRpcRequest {
  /// Creates a `"subscribe"` JSON-RPC request.
  #[inline]
  pub const fn subscribe(id: WsJsonRpcId, params: WsSubscribeParams) -> Self {
    Self {
      id,
      params: WsJsonRpcParams::Subscribe(params),
    }
  }

  /// Creates an `"unsubscribe"` JSON-RPC request.
  #[inline]
  pub const fn unsubscribe(id: WsJsonRpcId, params: WsSubscribeParams) -> Self {
    Self {
      id,
      params: WsJsonRpcParams::Unsubscribe(params),
    }
  }

  /// Creates a `"v1/create_order"` JSON-RPC request.
  #[inline]
  pub fn create_order(id: WsJsonRpcId, request: CreateOrderRequest) -> Self {
    Self {
      id,
      params: WsJsonRpcParams::CreateOrder(Box::new(request)),
    }
  }

  /// Creates a `"v1/cancel_order"` JSON-RPC request.
  #[inline]
  pub const fn cancel_order(id: WsJsonRpcId, request: CancelOrderRequest) -> Self {
    Self {
      id,
      params: WsJsonRpcParams::CancelOrder(request),
    }
  }

  /// Creates a `"v1/cancel_all_orders"` JSON-RPC request.
  #[inline]
  pub const fn cancel_all_orders(id: WsJsonRpcId, request: CancelAllOrdersRequest) -> Self {
    Self {
      id,
      params: WsJsonRpcParams::CancelAllOrders(request),
    }
  }

  /// Creates a `"v1/cancel_on_disconnect"` JSON-RPC request.
  #[inline]
  pub const fn cancel_on_disconnect(id: WsJsonRpcId, request: CancelOnDisconnectRequest) -> Self {
    Self {
      id,
      params: WsJsonRpcParams::CancelOnDisconnect(request),
    }
  }

  /// Returns the JSON-RPC method corresponding to this request.
  #[inline]
  pub const fn method(&self) -> WsMethod {
    self.params.method()
  }
}

#[cfg(feature = "serde")]
const _: () = {
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  use crate::utils::serde::BufferedValue;

  fn decode_buffered_params<E: DeError>(
    method: WsMethod,
    raw: BufferedValue,
  ) -> Result<WsJsonRpcParams, E> {
    match method {
      WsMethod::Subscribe => Ok(WsJsonRpcParams::Subscribe(raw.deserialize_into()?)),
      WsMethod::Unsubscribe => Ok(WsJsonRpcParams::Unsubscribe(raw.deserialize_into()?)),
      WsMethod::CreateOrder => Ok(WsJsonRpcParams::CreateOrder(Box::new(
        raw.deserialize_into()?,
      ))),
      WsMethod::CancelOrder => Ok(WsJsonRpcParams::CancelOrder(raw.deserialize_into()?)),
      WsMethod::CancelAllOrders => Ok(WsJsonRpcParams::CancelAllOrders(raw.deserialize_into()?)),
      WsMethod::CancelOnDisconnect => {
        Ok(WsJsonRpcParams::CancelOnDisconnect(raw.deserialize_into()?))
      }
    }
  }

  impl Serialize for WsJsonRpcRequest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut map = serializer.serialize_map(Some(4))?;
      map.serialize_entry("jsonrpc", "2.0")?;
      map.serialize_entry("method", &self.method())?;
      match &self.params {
        WsJsonRpcParams::Subscribe(p) | WsJsonRpcParams::Unsubscribe(p) => {
          map.serialize_entry("params", p)?;
        }
        WsJsonRpcParams::CreateOrder(p) => map.serialize_entry("params", p)?,
        WsJsonRpcParams::CancelOrder(p) => map.serialize_entry("params", p)?,
        WsJsonRpcParams::CancelAllOrders(p) => map.serialize_entry("params", p)?,
        WsJsonRpcParams::CancelOnDisconnect(p) => map.serialize_entry("params", p)?,
      }
      map.serialize_entry("id", &self.id)?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsJsonRpcRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct RequestVisitor;

      impl<'de> Visitor<'de> for RequestVisitor {
        type Value = WsJsonRpcRequest;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a GRVT WS JSON-RPC 2.0 request object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut jsonrpc: Option<Utf8Bytes> = None;
          let mut id: Option<WsJsonRpcId> = None;
          let mut method: Option<WsMethod> = None;
          let mut params: Option<WsJsonRpcParams> = None;
          let mut raw_params: Option<BufferedValue> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "jsonrpc" => {
                if jsonrpc.is_some() {
                  return Err(A::Error::duplicate_field("jsonrpc"));
                }
                let version: Utf8Bytes = map.next_value()?;
                if version.as_str() != "2.0" {
                  return Err(A::Error::custom(format_args!(
                    "unsupported jsonrpc version `{version}` (expected \"2.0\")"
                  )));
                }
                jsonrpc = Some(version);
              }
              "id" => {
                if id.is_some() {
                  return Err(A::Error::duplicate_field("id"));
                }
                id = Some(map.next_value()?);
              }
              "method" => {
                if method.is_some() {
                  return Err(A::Error::duplicate_field("method"));
                }
                method = Some(map.next_value()?);
              }
              "params" => {
                if params.is_some() || raw_params.is_some() {
                  return Err(A::Error::duplicate_field("params"));
                }
                if let Some(m) = method {
                  let parsed = match m {
                    WsMethod::Subscribe => WsJsonRpcParams::Subscribe(map.next_value()?),
                    WsMethod::Unsubscribe => WsJsonRpcParams::Unsubscribe(map.next_value()?),
                    WsMethod::CreateOrder => {
                      WsJsonRpcParams::CreateOrder(Box::new(map.next_value()?))
                    }
                    WsMethod::CancelOrder => WsJsonRpcParams::CancelOrder(map.next_value()?),
                    WsMethod::CancelAllOrders => {
                      WsJsonRpcParams::CancelAllOrders(map.next_value()?)
                    }
                    WsMethod::CancelOnDisconnect => {
                      WsJsonRpcParams::CancelOnDisconnect(map.next_value()?)
                    }
                  };
                  params = Some(parsed);
                } else {
                  raw_params = Some(map.next_value()?);
                }
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["jsonrpc", "id", "method", "params"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let _ = jsonrpc.ok_or_else(|| A::Error::missing_field("jsonrpc"))?;
          let id = id.ok_or_else(|| A::Error::missing_field("id"))?;
          let method = method.ok_or_else(|| A::Error::missing_field("method"))?;
          let params = match (params, raw_params) {
            (Some(p), None) => p,
            (None, Some(raw)) => decode_buffered_params(method, raw)?,
            (None, None) => return Err(A::Error::missing_field("params")),
            (Some(_), Some(_)) => unreachable!(),
          };

          Ok(WsJsonRpcRequest { id, params })
        }
      }

      deserializer.deserialize_map(RequestVisitor)
    }
  }
};

/// JSON-RPC 2.0 error object returned inside [`WsSubscribeAck`] or [`WsJsonRpcResponse`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsJsonRpcError {
  /// Numeric GRVT or JSON-RPC error code.
  code: ErrorCode,
  /// Human-readable error message.
  #[view(get(const = false))]
  message: Utf8Bytes,
  /// Optional HTTP-style status code echoed on GRVT WS errors.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status: Option<u16>,
}

/// Subscribe / unsubscribe acknowledgement result body inside [`WsSubscribeAck`].
///
/// Note that `first_sequence_number` and `latest_sequence_number` are arrays of stringified
/// integers (`["260051"]`, `["260050"]`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsSubscribeAckResult {
  /// Acknowledged stream name.
  stream: WsStream,
  /// Newly subscribed selector strings.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  subs: ThinVec<Utf8Bytes>,
  /// Unsubscribed selector strings.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  unsubs: ThinVec<Utf8Bytes>,
  /// Number of initial snapshots emitted per subscribed selector.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  num_snapshots: ThinVec<u32>,
  /// First delta sequence number expected after snapshot per selector.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  first_sequence_number: ThinVec<SequenceNumber>,
  /// Latest sequence number at subscription time per selector.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  latest_sequence_number: ThinVec<SequenceNumber>,
}

/// Server-to-client JSON-RPC 2.0 acknowledgement for `"subscribe"` / `"unsubscribe"`.
///
/// Live GRVT responses echo `"method": "subscribe"` alongside `"result"` and `"id"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsSubscribeAck {
  /// JSON-RPC protocol version (`"2.0"`).
  #[view(get(const = false))]
  jsonrpc: Utf8Bytes,
  /// Correlated request identifier.
  id: WsJsonRpcId,
  /// Echoed JSON-RPC method (`"subscribe"` or `"unsubscribe"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  method: Option<WsMethod>,
  /// Present on successful subscription acknowledgements.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  result: Option<WsSubscribeAckResult>,
  /// Present when the subscription request failed.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error: Option<WsJsonRpcError>,
}

impl WsSubscribeAck {
  /// Returns `true` if `result` is present and `error` is `None`.
  #[inline]
  pub const fn is_ok(&self) -> bool {
    self.result.is_some() && self.error.is_none()
  }

  /// Returns `true` if `error` is present or `result` is `None`.
  #[inline]
  pub const fn is_error(&self) -> bool {
    !self.is_ok()
  }
}

/// Generic JSON-RPC 2.0 response envelope for trading RPCs over Trade Data WebSocket
/// (`v1/create_order`, `v1/cancel_order`, `v1/cancel_all_orders`, `v1/cancel_on_disconnect`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(bound(deserialize = "T: Deserialize<'de>")))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsJsonRpcResponse<T> {
  /// JSON-RPC protocol version (`"2.0"`).
  #[view(get(const = false))]
  jsonrpc: Utf8Bytes,
  /// Correlated request identifier.
  id: WsJsonRpcId,
  /// Echoed JSON-RPC method, if returned by the gateway.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  method: Option<WsMethod>,
  /// Typed RPC result payload on success.
  #[view(get(by = as_ref))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      deserialize_with = "deserialize_trade_result"
    )
  )]
  result: Option<T>,
  /// Structured error object on failure.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error: Option<WsJsonRpcError>,
}

impl<T> WsJsonRpcResponse<T> {
  /// Returns `true` if `result` is present and `error` is `None`.
  #[inline]
  pub const fn is_ok(&self) -> bool {
    self.result.is_some() && self.error.is_none()
  }

  /// Returns `true` if `error` is present or `result` is `None`.
  #[inline]
  pub const fn is_error(&self) -> bool {
    !self.is_ok()
  }

  /// Consumes the response and returns the inner `result`, if present.
  #[inline]
  pub fn into_result(self) -> Option<T> {
    self.result
  }
}

/// Generic WebSocket push envelope
/// (`{"stream", "selector", "sequence_number", "prev_sequence_number"?, "feed"}`).
///
/// Snapshot frames carry `sequence_number: "0"`; subsequent delta frames increment strictly so
/// `prev_sequence_number == last_seq`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(bound(deserialize = "T: Deserialize<'de>")))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsPushEnvelope<T> {
  /// Source `v1.*` channel identifier.
  stream: WsStream,
  /// Selector string that produced this push frame.
  #[view(get(const = false))]
  selector: Utf8Bytes,
  /// Monotonic sequence number encoded as a decimal string (`"0"` for snapshots).
  sequence_number: SequenceNumber,
  /// Previous sequence number emitted on this selector (`"0"` on initial snapshots).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  prev_sequence_number: Option<SequenceNumber>,
  /// Typed channel payload.
  #[view(get(by = ref))]
  feed: T,
}

impl<T> WsPushEnvelope<T> {
  /// Returns `true` if `sequence_number` is `0` (snapshot frame).
  #[inline]
  pub const fn is_snapshot(&self) -> bool {
    self.sequence_number.is_snapshot()
  }

  /// Returns `true` if this delta frame connects contiguously after `last_seq`
  /// (`self.prev_sequence_number == Some(last_seq)`).
  #[inline]
  pub const fn is_contiguous_after(&self, last_seq: SequenceNumber) -> bool {
    match self.prev_sequence_number {
      Some(prev) => prev.get() == last_seq.get(),
      None => false,
    }
  }

  /// Consumes the envelope and returns the inner `feed`.
  #[inline]
  pub fn into_feed(self) -> T {
    self.feed
  }
}

/// Typed discriminated WebSocket feed event covering all 16 public and private GRVT channels.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsFeedEvent {
  /// Mini-ticker snapshot (`v1.mini.s`).
  MiniSnapshot(Box<MiniTicker>),
  /// Mini-ticker delta (`v1.mini.d`).
  MiniDelta(Box<MiniTicker>),
  /// Full ticker snapshot (`v1.ticker.s`).
  TickerSnapshot(Box<Ticker>),
  /// Full ticker delta (`v1.ticker.d`).
  TickerDelta(Box<Ticker>),
  /// L2 order book snapshot (`v1.book.s`).
  BookSnapshot(OrderBook),
  /// L2 order book delta (`v1.book.d`).
  BookDelta(OrderBook),
  /// Public trade execution (`v1.trade`).
  Trade(PublicTrade),
  /// Candlestick bar update (`v1.candle`).
  Candle(Kline),
  /// Private order update (`v1.order`).
  Order(Box<Order>),
  /// Private order state update (`v1.state`).
  OrderState(OrderStateFeed),
  /// Private cancel TTL expiry update (`v1.cancel`).
  Cancel(CancelStatusFeed),
  /// Private position update (`v1.position`).
  Position(Box<Position>),
  /// Private trade fill execution (`v1.fill`).
  Fill(Box<Fill>),
  /// Private internal transfer notification (`v1.transfer`).
  Transfer(Box<TransferRecord>),
  /// Private deposit notification (`v1.deposit`).
  Deposit(Box<DepositRecord>),
  /// Private withdrawal notification (`v1.withdrawal`).
  Withdrawal(Box<WithdrawalRecord>),
}

impl WsFeedEvent {
  /// Returns the [`WsStream`] tag corresponding to this event variant.
  #[inline]
  pub const fn stream(&self) -> WsStream {
    match self {
      Self::MiniSnapshot(_) => WsStream::MiniSnapshot,
      Self::MiniDelta(_) => WsStream::MiniDelta,
      Self::TickerSnapshot(_) => WsStream::TickerSnapshot,
      Self::TickerDelta(_) => WsStream::TickerDelta,
      Self::BookSnapshot(_) => WsStream::BookSnapshot,
      Self::BookDelta(_) => WsStream::BookDelta,
      Self::Trade(_) => WsStream::Trade,
      Self::Candle(_) => WsStream::Candle,
      Self::Order(_) => WsStream::Order,
      Self::OrderState(_) => WsStream::OrderState,
      Self::Cancel(_) => WsStream::Cancel,
      Self::Position(_) => WsStream::Position,
      Self::Fill(_) => WsStream::Fill,
      Self::Transfer(_) => WsStream::Transfer,
      Self::Deposit(_) => WsStream::Deposit,
      Self::Withdrawal(_) => WsStream::Withdrawal,
    }
  }
}

/// Complete typed GRVT WebSocket push message combining envelope metadata with a strongly-typed
/// [`WsFeedEvent`].
///
/// Uses a custom `MapAccess` visitor with `BufferedValue` fallback so payloads arriving before
/// `"stream"` (including `serde_json::from_value`, which iterates keys alphabetically and always
/// yields `"feed"` before `"stream"`) deserialize losslessly with full `strict-serde` checks.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct WsPushMessage {
  /// Selector string that produced this push frame.
  #[view(get(const = false))]
  selector: Utf8Bytes,
  /// Monotonic sequence number (`"0"` for snapshots).
  sequence_number: SequenceNumber,
  /// Previous sequence number emitted on this selector.
  prev_sequence_number: Option<SequenceNumber>,
  /// Typed channel event payload.
  event: WsFeedEvent,
}

impl WsPushMessage {
  /// Returns the [`WsStream`] channel tag of this push message.
  #[inline]
  pub const fn stream(&self) -> WsStream {
    self.event.stream()
  }

  /// Returns `true` if `sequence_number` is `0` (snapshot frame).
  #[inline]
  pub const fn is_snapshot(&self) -> bool {
    self.sequence_number.is_snapshot()
  }

  /// Returns `true` if `self.prev_sequence_number == Some(last_seq)`.
  #[inline]
  pub const fn is_contiguous_after(&self, last_seq: SequenceNumber) -> bool {
    match self.prev_sequence_number {
      Some(prev) => prev.get() == last_seq.get(),
      None => false,
    }
  }

  /// Consumes this push message and returns its [`WsFeedEvent`].
  #[inline]
  pub fn into_event(self) -> WsFeedEvent {
    self.event
  }
}

#[cfg(feature = "serde")]
const _: () = {
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  use crate::utils::serde::BufferedValue;

  fn decode_buffered_feed<E: DeError>(
    stream: WsStream,
    raw: BufferedValue,
  ) -> Result<WsFeedEvent, E> {
    match stream {
      WsStream::MiniSnapshot => Ok(WsFeedEvent::MiniSnapshot(Box::new(raw.deserialize_into()?))),
      WsStream::MiniDelta => Ok(WsFeedEvent::MiniDelta(Box::new(raw.deserialize_into()?))),
      WsStream::TickerSnapshot => Ok(WsFeedEvent::TickerSnapshot(Box::new(
        raw.deserialize_into()?,
      ))),
      WsStream::TickerDelta => Ok(WsFeedEvent::TickerDelta(Box::new(raw.deserialize_into()?))),
      WsStream::BookSnapshot => Ok(WsFeedEvent::BookSnapshot(raw.deserialize_into()?)),
      WsStream::BookDelta => Ok(WsFeedEvent::BookDelta(raw.deserialize_into()?)),
      WsStream::Trade => Ok(WsFeedEvent::Trade(raw.deserialize_into()?)),
      WsStream::Candle => Ok(WsFeedEvent::Candle(raw.deserialize_into()?)),
      WsStream::Order => Ok(WsFeedEvent::Order(Box::new(raw.deserialize_into()?))),
      WsStream::OrderState => Ok(WsFeedEvent::OrderState(raw.deserialize_into()?)),
      WsStream::Cancel => Ok(WsFeedEvent::Cancel(raw.deserialize_into()?)),
      WsStream::Position => Ok(WsFeedEvent::Position(Box::new(raw.deserialize_into()?))),
      WsStream::Fill => Ok(WsFeedEvent::Fill(Box::new(raw.deserialize_into()?))),
      WsStream::Transfer => Ok(WsFeedEvent::Transfer(Box::new(raw.deserialize_into()?))),
      WsStream::Deposit => Ok(WsFeedEvent::Deposit(Box::new(raw.deserialize_into()?))),
      WsStream::Withdrawal => Ok(WsFeedEvent::Withdrawal(Box::new(raw.deserialize_into()?))),
    }
  }

  impl Serialize for WsPushMessage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let len = if self.prev_sequence_number.is_some() {
        5
      } else {
        4
      };
      let mut map = serializer.serialize_map(Some(len))?;
      map.serialize_entry("stream", &self.stream())?;
      map.serialize_entry("selector", self.selector.as_str())?;
      map.serialize_entry("sequence_number", &self.sequence_number)?;
      if let Some(prev) = self.prev_sequence_number {
        map.serialize_entry("prev_sequence_number", &prev)?;
      }
      match &self.event {
        WsFeedEvent::MiniSnapshot(v) | WsFeedEvent::MiniDelta(v) => {
          map.serialize_entry("feed", v)?;
        }
        WsFeedEvent::TickerSnapshot(v) | WsFeedEvent::TickerDelta(v) => {
          map.serialize_entry("feed", v)?;
        }
        WsFeedEvent::BookSnapshot(v) | WsFeedEvent::BookDelta(v) => {
          map.serialize_entry("feed", v)?;
        }
        WsFeedEvent::Trade(v) => map.serialize_entry("feed", v)?,
        WsFeedEvent::Candle(v) => map.serialize_entry("feed", v)?,
        WsFeedEvent::Order(v) => map.serialize_entry("feed", v)?,
        WsFeedEvent::OrderState(v) => map.serialize_entry("feed", v)?,
        WsFeedEvent::Cancel(v) => map.serialize_entry("feed", v)?,
        WsFeedEvent::Position(v) => map.serialize_entry("feed", v)?,
        WsFeedEvent::Fill(v) => map.serialize_entry("feed", v)?,
        WsFeedEvent::Transfer(v) => map.serialize_entry("feed", v)?,
        WsFeedEvent::Deposit(v) => map.serialize_entry("feed", v)?,
        WsFeedEvent::Withdrawal(v) => map.serialize_entry("feed", v)?,
      }
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsPushMessage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct PushVisitor;

      impl<'de> Visitor<'de> for PushVisitor {
        type Value = WsPushMessage;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a GRVT WS push message object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut stream: Option<WsStream> = None;
          let mut selector: Option<Utf8Bytes> = None;
          let mut sequence_number: Option<SequenceNumber> = None;
          let mut prev_sequence_number: Option<Option<SequenceNumber>> = None;
          let mut event: Option<WsFeedEvent> = None;
          let mut raw_feed: Option<BufferedValue> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "stream" => {
                if stream.is_some() {
                  return Err(A::Error::duplicate_field("stream"));
                }
                stream = Some(map.next_value()?);
              }
              "selector" => {
                if selector.is_some() {
                  return Err(A::Error::duplicate_field("selector"));
                }
                selector = Some(map.next_value()?);
              }
              "sequence_number" => {
                if sequence_number.is_some() {
                  return Err(A::Error::duplicate_field("sequence_number"));
                }
                sequence_number = Some(map.next_value()?);
              }
              "prev_sequence_number" => {
                if prev_sequence_number.is_some() {
                  return Err(A::Error::duplicate_field("prev_sequence_number"));
                }
                prev_sequence_number = Some(map.next_value()?);
              }
              "feed" => {
                if event.is_some() || raw_feed.is_some() {
                  return Err(A::Error::duplicate_field("feed"));
                }
                if let Some(ch) = stream {
                  let parsed = match ch {
                    WsStream::MiniSnapshot => {
                      WsFeedEvent::MiniSnapshot(Box::new(map.next_value()?))
                    }
                    WsStream::MiniDelta => WsFeedEvent::MiniDelta(Box::new(map.next_value()?)),
                    WsStream::TickerSnapshot => {
                      WsFeedEvent::TickerSnapshot(Box::new(map.next_value()?))
                    }
                    WsStream::TickerDelta => WsFeedEvent::TickerDelta(Box::new(map.next_value()?)),
                    WsStream::BookSnapshot => WsFeedEvent::BookSnapshot(map.next_value()?),
                    WsStream::BookDelta => WsFeedEvent::BookDelta(map.next_value()?),
                    WsStream::Trade => WsFeedEvent::Trade(map.next_value()?),
                    WsStream::Candle => WsFeedEvent::Candle(map.next_value()?),
                    WsStream::Order => WsFeedEvent::Order(Box::new(map.next_value()?)),
                    WsStream::OrderState => WsFeedEvent::OrderState(map.next_value()?),
                    WsStream::Cancel => WsFeedEvent::Cancel(map.next_value()?),
                    WsStream::Position => WsFeedEvent::Position(Box::new(map.next_value()?)),
                    WsStream::Fill => WsFeedEvent::Fill(Box::new(map.next_value()?)),
                    WsStream::Transfer => WsFeedEvent::Transfer(Box::new(map.next_value()?)),
                    WsStream::Deposit => WsFeedEvent::Deposit(Box::new(map.next_value()?)),
                    WsStream::Withdrawal => WsFeedEvent::Withdrawal(Box::new(map.next_value()?)),
                  };
                  event = Some(parsed);
                } else {
                  raw_feed = Some(map.next_value()?);
                }
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &[
                    "stream",
                    "selector",
                    "sequence_number",
                    "prev_sequence_number",
                    "feed",
                  ],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let stream = stream.ok_or_else(|| A::Error::missing_field("stream"))?;
          let selector = selector.ok_or_else(|| A::Error::missing_field("selector"))?;
          let sequence_number =
            sequence_number.ok_or_else(|| A::Error::missing_field("sequence_number"))?;
          let event = match (event, raw_feed) {
            (Some(ev), None) => ev,
            (None, Some(raw)) => decode_buffered_feed(stream, raw)?,
            (None, None) => return Err(A::Error::missing_field("feed")),
            (Some(_), Some(_)) => unreachable!(),
          };

          Ok(WsPushMessage {
            selector,
            sequence_number,
            prev_sequence_number: prev_sequence_number.flatten(),
            event,
          })
        }
      }

      deserializer.deserialize_map(PushVisitor)
    }
  }
};
