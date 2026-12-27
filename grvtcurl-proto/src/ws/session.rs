//! Transport-blind GRVT JSON-RPC 2.0 WebSocket session state machine built on `tidecurl_utils`.

use std::{
  boxed::Box,
  collections::{BTreeMap, VecDeque},
  vec::Vec,
};

use grvtcurl_types::{
  SequenceNumber, ThinVec, Utf8Bytes,
  rest::trading::{
    AckResponse, CancelAllOrdersRequest, CancelOnDisconnectRequest, CancelOrderRequest,
    CreateOrderRequest, Order,
  },
  ws::{
    WsJsonRpcError, WsJsonRpcId, WsJsonRpcRequest, WsJsonRpcResponse, WsMethod, WsPushMessage,
    WsSelector, WsStream, WsSubscribeAck, WsSubscribeParams,
  },
};
use tidecurl_utils::{
  HeartbeatAction, HeartbeatConfig, HeartbeatTracker, JsonCodec, SubscriptionSet,
  http::trim_ascii_whitespace, utf8_from_string,
};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError, WsProtocolError},
  http::trading::{validate_cancel_order, validate_create_order},
};

/// Registered `(stream, rendered_selector)` subscription key tracked by [`WsSession`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct StreamSubscription {
  /// Target `v1.*` channel identifier.
  stream: WsStream,
  /// Canonical wire selector string (for example, `"BTC_USDT_Perp@500"`).
  #[view(get(const = false))]
  selector: Utf8Bytes,
}

impl StreamSubscription {
  /// Builds a [`StreamSubscription`] from a [`WsStream`] and typed [`WsSelector`].
  #[inline]
  pub fn from_selector(stream: WsStream, selector: &WsSelector) -> Self {
    Self {
      stream,
      selector: selector.to_utf8_bytes(),
    }
  }
}

fn selector_primary(stream: WsStream, selector: &str) -> &str {
  match stream {
    WsStream::Order
    | WsStream::OrderState
    | WsStream::Cancel
    | WsStream::Position
    | WsStream::Fill => selector
      .split_once('-')
      .map_or(selector, |(primary, _)| primary),
    WsStream::Transfer | WsStream::Deposit | WsStream::Withdrawal => selector,
    _ => selector
      .split_once('@')
      .map_or(selector, |(primary, _)| primary),
  }
}

/// Configuration for [`WsSession`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct WsSessionConfig {
  /// Heartbeat ping/pong idle timeouts.
  #[view(new(init(value = HeartbeatConfig::new())))]
  heartbeat: HeartbeatConfig,
  /// Whether to request `useGlobalSequenceNumber: true` on `subscribe` RPC frames.
  #[view(new(init(value = false)))]
  use_global_sequence_number: bool,
}

impl Default for WsSessionConfig {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Outbound transport action emitted by [`WsSession`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsOutbound {
  /// Send a UTF-8 JSON-RPC 2.0 WebSocket text frame.
  SendText(Utf8Bytes),
  /// Send a WebSocket protocol Ping frame.
  SendPing,
  /// Send a WebSocket protocol Pong frame echoing the server's Ping payload.
  SendPong(Vec<u8>),
  /// Close the current transport socket and reconnect (pong timeout).
  Reconnect,
}

/// Inbound protocol event emitted by [`WsSession`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsEvent {
  /// Transport connected and desired subscriptions queued for replay.
  Connected,
  /// Transport disconnected; desired subscriptions retained for reconnect replay.
  Disconnected,
  /// Server acknowledged a `subscribe` or `unsubscribe` JSON-RPC request.
  SubscribeAck(WsSubscribeAck),
  /// Server returned an order result for a Trade WS `v1/create_order` RPC.
  RpcOrderResponse(Box<WsJsonRpcResponse<Order>>),
  /// Server returned a boolean ack result for a Trade WS cancel / cancel-on-disconnect RPC.
  RpcAckResponse(WsJsonRpcResponse<AckResponse>),
  /// Server returned a JSON-RPC 2.0 error object for a correlated request.
  RpcError {
    /// Echoed JSON-RPC correlation ID.
    id: WsJsonRpcId,
    /// Structured JSON-RPC error object.
    error: WsJsonRpcError,
  },
  /// Typed push message decoded from a subscribed channel (`v1.*`).
  Push(Box<WsPushMessage>),
  /// Sequence discontinuity detected on a subscribed `(stream, selector)` push feed.
  SequenceGap {
    /// Affected channel.
    stream: WsStream,
    /// Affected selector string.
    selector: Utf8Bytes,
    /// Expected predecessor sequence number.
    expected_prev: SequenceNumber,
    /// Observed predecessor sequence number.
    received_prev: SequenceNumber,
  },
}

/// Deterministic, clock-free Sans-I/O GRVT WebSocket JSON-RPC 2.0 session state machine.
///
/// Works identically for public Market Data WebSockets (`wss://market-data.grvt.io/ws/full`) and
/// authenticated Trade Data WebSockets (`wss://trades.grvt.io/ws/full`), including reconnect
/// subscription replay, per-selector sequence-gap detection, and Trade WS JSON-RPC trading calls.
#[derive(Debug, Clone)]
pub struct WsSession {
  config: WsSessionConfig,
  connected: bool,
  heartbeat: HeartbeatTracker,
  subscriptions: SubscriptionSet<StreamSubscription>,
  sequences: BTreeMap<StreamSubscription, SequenceNumber>,
  next_rpc_id: u64,
  pending_methods: BTreeMap<WsJsonRpcId, WsMethod>,
  outbound: VecDeque<WsOutbound>,
  events: VecDeque<WsEvent>,
}

impl WsSession {
  /// Creates a new disconnected [`WsSession`] with `config`.
  #[inline]
  pub const fn new(config: WsSessionConfig) -> Self {
    Self {
      config,
      connected: false,
      heartbeat: HeartbeatTracker::new(config.heartbeat(), 0),
      subscriptions: SubscriptionSet::new(),
      sequences: BTreeMap::new(),
      next_rpc_id: 1,
      pending_methods: BTreeMap::new(),
      outbound: VecDeque::new(),
      events: VecDeque::new(),
    }
  }

  /// Returns the active [`WsSessionConfig`].
  #[inline]
  pub const fn config(&self) -> WsSessionConfig {
    self.config
  }

  /// Returns `true` when the transport is marked connected.
  #[inline]
  pub const fn is_connected(&self) -> bool {
    self.connected
  }

  /// Returns all desired subscriptions registered on this session.
  #[inline]
  pub fn desired_subscriptions(&self) -> &[StreamSubscription] {
    self.subscriptions.desired()
  }

  /// Returns all server-confirmed subscriptions on the active connection.
  #[inline]
  pub fn confirmed_subscriptions(&self) -> &[StreamSubscription] {
    self.subscriptions.confirmed()
  }

  /// Pops the next outbound transport action, if any.
  #[inline]
  pub fn poll_outbound(&mut self) -> Option<WsOutbound> {
    self.outbound.pop_front()
  }

  /// Pops the next decoded inbound protocol event, if any.
  #[inline]
  pub fn poll_event(&mut self) -> Option<WsEvent> {
    self.events.pop_front()
  }

  fn alloc_id(&mut self) -> WsJsonRpcId {
    let id = WsJsonRpcId::new(self.next_rpc_id);
    self.next_rpc_id = self.next_rpc_id.saturating_add(1);
    id
  }

  fn enqueue_rpc<C: JsonCodec>(
    &mut self,
    req: &WsJsonRpcRequest,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    let bytes = codec.encode_vec(req).map_err(EncodeError::from)?;
    let text = std::string::String::from_utf8(bytes)
      .map_err(|_| DecodeError::InvalidUtf8(Utf8Bytes::from_static("non-UTF-8 JSON-RPC frame")))?;
    self
      .outbound
      .push_back(WsOutbound::SendText(utf8_from_string(text)));
    Ok(())
  }

  fn build_subscribe_params(
    &self,
    stream: WsStream,
    selectors: Vec<Utf8Bytes>,
  ) -> WsSubscribeParams {
    let rendered = ThinVec::from(selectors);
    let mut params = WsSubscribeParams::new(stream, rendered);
    if self.config.use_global_sequence_number() {
      params = params.with_use_global_sequence_number(true);
    }
    params
  }

  /// Notifies the session that the WebSocket transport connected at `now_ms`.
  ///
  /// Resets heartbeat and sequence state and replays all desired subscriptions grouped by
  /// [`WsStream`].
  pub fn on_connected<C: JsonCodec>(
    &mut self,
    now_ms: u64,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    self.connected = true;
    self.heartbeat.reset(now_ms);
    self.subscriptions.on_disconnected();
    self.sequences.clear();
    self.pending_methods.clear();
    self.events.push_back(WsEvent::Connected);

    let mut grouped: BTreeMap<WsStream, Vec<Utf8Bytes>> = BTreeMap::new();
    for sub in self.subscriptions.desired() {
      grouped
        .entry(sub.stream())
        .or_default()
        .push(Utf8Bytes::copy_from_str(sub.selector()));
    }
    for (stream, selectors) in grouped {
      let id = self.alloc_id();
      let params = self.build_subscribe_params(stream, selectors);
      let req = WsJsonRpcRequest::subscribe(id, params);
      self.enqueue_rpc(&req, codec)?;
      self.pending_methods.insert(id, WsMethod::Subscribe);
    }
    Ok(())
  }

  /// Notifies the session that the WebSocket transport disconnected.
  pub fn on_disconnected(&mut self) {
    self.connected = false;
    self.outbound.clear();
    self.subscriptions.on_disconnected();
    self.sequences.clear();
    self.pending_methods.clear();
    self.events.push_back(WsEvent::Disconnected);
  }

  /// Registers selectors on `stream` and, when connected, sends a `"subscribe"` JSON-RPC frame for
  /// newly added selectors.
  pub fn subscribe<C: JsonCodec>(
    &mut self,
    stream: WsStream,
    selectors: impl IntoIterator<Item = WsSelector>,
    codec: &C,
  ) -> Result<Option<WsJsonRpcId>, WsProtocolError> {
    let mut added = Vec::new();
    for selector in selectors {
      let sub = StreamSubscription::from_selector(stream, &selector);
      let primary = selector_primary(stream, sub.selector());
      let replaced: Vec<_> = self
        .subscriptions
        .desired()
        .iter()
        .filter(|old| {
          old.stream() == stream
            && *old != &sub
            && selector_primary(stream, old.selector()) == primary
        })
        .cloned()
        .collect();
      if !replaced.is_empty() {
        added.retain(|old: &Utf8Bytes| selector_primary(stream, old.as_str()) != primary);
        for old in replaced {
          self.subscriptions.remove_desired(&old);
          self.sequences.remove(&old);
        }
      }
      if self.subscriptions.add_desired(sub.clone()) {
        added.push(Utf8Bytes::copy_from_str(sub.selector()));
      }
    }
    if !self.connected || added.is_empty() {
      return Ok(None);
    }
    let id = self.alloc_id();
    let params = self.build_subscribe_params(stream, added);
    let req = WsJsonRpcRequest::subscribe(id, params);
    self.enqueue_rpc(&req, codec)?;
    self.pending_methods.insert(id, WsMethod::Subscribe);
    Ok(Some(id))
  }

  /// Removes selectors on `stream` and, when connected, sends an `"unsubscribe"` JSON-RPC frame
  /// for removed selectors.
  pub fn unsubscribe<C: JsonCodec>(
    &mut self,
    stream: WsStream,
    selectors: impl IntoIterator<Item = WsSelector>,
    codec: &C,
  ) -> Result<Option<WsJsonRpcId>, WsProtocolError> {
    let mut removed = Vec::new();
    for selector in selectors {
      let sub = StreamSubscription::from_selector(stream, &selector);
      if let Some(old) = self.subscriptions.remove_desired(&sub) {
        self.sequences.remove(&old);
        removed.push(Utf8Bytes::copy_from_str(old.selector()));
      }
    }
    if !self.connected || removed.is_empty() {
      return Ok(None);
    }
    let id = self.alloc_id();
    let params = self.build_subscribe_params(stream, removed);
    let req = WsJsonRpcRequest::unsubscribe(id, params);
    self.enqueue_rpc(&req, codec)?;
    self.pending_methods.insert(id, WsMethod::Unsubscribe);
    Ok(Some(id))
  }

  /// Queues a Trade WS JSON-RPC `"v1/create_order"` frame and returns its correlation ID.
  pub fn send_create_order<C: JsonCodec>(
    &mut self,
    request: CreateOrderRequest,
    codec: &C,
  ) -> Result<WsJsonRpcId, WsProtocolError> {
    validate_create_order(&request)?;
    let id = self.alloc_id();
    let rpc = WsJsonRpcRequest::create_order(id, request);
    self.enqueue_rpc(&rpc, codec)?;
    self.pending_methods.insert(id, WsMethod::CreateOrder);
    Ok(id)
  }

  /// Queues a Trade WS JSON-RPC `"v1/cancel_order"` frame and returns its correlation ID.
  pub fn send_cancel_order<C: JsonCodec>(
    &mut self,
    request: CancelOrderRequest,
    codec: &C,
  ) -> Result<WsJsonRpcId, WsProtocolError> {
    validate_cancel_order(&request)?;
    let id = self.alloc_id();
    let rpc = WsJsonRpcRequest::cancel_order(id, request);
    self.enqueue_rpc(&rpc, codec)?;
    self.pending_methods.insert(id, WsMethod::CancelOrder);
    Ok(id)
  }

  /// Queues a Trade WS JSON-RPC `"v1/cancel_all_orders"` frame and returns its correlation ID.
  pub fn send_cancel_all_orders<C: JsonCodec>(
    &mut self,
    request: CancelAllOrdersRequest,
    codec: &C,
  ) -> Result<WsJsonRpcId, WsProtocolError> {
    let id = self.alloc_id();
    let rpc = WsJsonRpcRequest::cancel_all_orders(id, request);
    self.enqueue_rpc(&rpc, codec)?;
    self.pending_methods.insert(id, WsMethod::CancelAllOrders);
    Ok(id)
  }

  /// Queues a Trade WS JSON-RPC `"v1/cancel_on_disconnect"` frame and returns its correlation ID.
  pub fn send_cancel_on_disconnect<C: JsonCodec>(
    &mut self,
    request: CancelOnDisconnectRequest,
    codec: &C,
  ) -> Result<WsJsonRpcId, WsProtocolError> {
    let id = self.alloc_id();
    let rpc = WsJsonRpcRequest::cancel_on_disconnect(id, request);
    self.enqueue_rpc(&rpc, codec)?;
    self
      .pending_methods
      .insert(id, WsMethod::CancelOnDisconnect);
    Ok(id)
  }

  /// Records an inbound server Ping frame at `now_ms` and queues a matching Pong reply.
  pub fn on_ping(&mut self, payload: Vec<u8>, now_ms: u64) {
    self.heartbeat.on_activity(now_ms);
    self.outbound.push_back(WsOutbound::SendPong(payload));
  }

  /// Records an inbound server Pong frame at `now_ms`.
  #[inline]
  pub fn on_pong(&mut self, now_ms: u64) {
    self.heartbeat.on_activity(now_ms);
  }

  /// Evaluates heartbeat liveness timers at `now_ms`.
  pub fn tick(&mut self, now_ms: u64) {
    if !self.connected {
      return;
    }
    match self.heartbeat.tick(now_ms) {
      HeartbeatAction::None => {}
      HeartbeatAction::SendPing => self.outbound.push_back(WsOutbound::SendPing),
      HeartbeatAction::Reconnect => self.outbound.push_back(WsOutbound::Reconnect),
    }
  }

  /// Processes an inbound UTF-8 WebSocket text frame received at `now_ms`.
  pub fn on_text<C: JsonCodec>(
    &mut self,
    text: &str,
    now_ms: u64,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    self.heartbeat.on_activity(now_ms);
    let trimmed = trim_ascii_whitespace(text.as_bytes());
    if trimmed.is_empty() {
      return Ok(());
    }

    // Fast path: push feed frame (`stream` + `selector` + `sequence_number` + `feed`).
    if let Ok(push) = codec.decode_slice::<WsPushMessage>(trimmed) {
      self.track_push_sequence(&push);
      self.events.push_back(WsEvent::Push(Box::new(push)));
      return Ok(());
    }

    // Control / subscription ACK or generic JSON-RPC error frame.
    if let Ok(ack) = codec.decode_slice::<WsSubscribeAck>(trimmed) {
      self.pending_methods.remove(&ack.id());
      if let Some(error) = ack.error() {
        self.events.push_back(WsEvent::RpcError {
          id: ack.id(),
          error: error.clone(),
        });
        return Ok(());
      }
      if let Some(result) = ack.result() {
        let stream = result.stream();
        for sel in result.subs() {
          let sub = StreamSubscription::new(stream, sel.clone());
          if self.subscriptions.is_desired(&sub) {
            self.subscriptions.mark_confirmed(sub);
          }
        }
        for sel in result.unsubs() {
          let sub = StreamSubscription::new(stream, sel.clone());
          self.subscriptions.mark_unconfirmed(&sub);
          self.sequences.remove(&sub);
        }
        self.events.push_back(WsEvent::SubscribeAck(ack));
        return Ok(());
      }
    }

    // Trade WS JSON-RPC order response (`v1/create_order`).
    if let Ok(resp) = codec.decode_slice::<WsJsonRpcResponse<Order>>(trimmed) {
      self.pending_methods.remove(&resp.id());
      if let Some(error) = resp.error() {
        self.events.push_back(WsEvent::RpcError {
          id: resp.id(),
          error: error.clone(),
        });
        return Ok(());
      }
      if resp.result().is_some() {
        self
          .events
          .push_back(WsEvent::RpcOrderResponse(Box::new(resp)));
        return Ok(());
      }
    }

    // Trade WS JSON-RPC ack response (`v1/cancel_order`, `v1/cancel_all_orders`,
    // `v1/cancel_on_disconnect`).
    match codec.decode_slice::<WsJsonRpcResponse<AckResponse>>(trimmed) {
      Ok(resp) => {
        self.pending_methods.remove(&resp.id());
        if let Some(error) = resp.error() {
          self.events.push_back(WsEvent::RpcError {
            id: resp.id(),
            error: error.clone(),
          });
          return Ok(());
        }
        if resp.result().is_some() {
          self.events.push_back(WsEvent::RpcAckResponse(resp));
          return Ok(());
        }
        Err(WsProtocolError::Decode(DecodeError::from(
          tidecurl_utils::JsonError::new("unrecognized GRVT WebSocket JSON-RPC response"),
        )))
      }
      Err(err) => Err(WsProtocolError::Decode(DecodeError::from(err))),
    }
  }

  fn track_push_sequence(&mut self, msg: &WsPushMessage) {
    let key = StreamSubscription::new(msg.stream(), Utf8Bytes::copy_from_str(msg.selector()));
    let seq = msg.sequence_number();
    if seq.is_snapshot() {
      self.sequences.insert(key, seq);
      return;
    }
    if let Some(&prev_seq) = self.sequences.get(&key)
      && !prev_seq.is_snapshot()
      && let Some(received_prev) = msg.prev_sequence_number()
      && received_prev.get() != prev_seq.get()
    {
      self.sequences.remove(&key);
      self.events.push_back(WsEvent::SequenceGap {
        stream: msg.stream(),
        selector: Utf8Bytes::copy_from_str(msg.selector()),
        expected_prev: prev_seq,
        received_prev,
      });
      return;
    }
    self.sequences.insert(key, seq);
  }
}
