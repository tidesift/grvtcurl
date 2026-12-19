//! Synchronous and asynchronous JSON-RPC 2.0 WebSocket clients for GRVT's Market Data and Trade
//! Data streams built on [`tidecurl_transport`] and [`grvtcurl_proto::ws`].

use core::time::Duration;
use std::time::Instant;

use grvtcurl_proto::{
  DecodeError, DefaultJsonCodec, EndpointConfigError, EndpointHost, EndpointOptions, Endpoints,
  Environment, SessionAuthHeaders, WsEvent, WsOutbound, WsProtocolError, WsSession,
  WsSessionConfig,
  network::{COOKIE_HEADER, X_GRVT_ACCOUNT_ID_HEADER},
};
use grvtcurl_types::{
  Utf8Bytes,
  rest::{
    auth::SessionCredentials,
    trading::{
      CancelAllOrdersRequest, CancelOnDisconnectRequest, CancelOrderRequest, CreateOrderRequest,
    },
  },
  ws::{WsJsonRpcId, WsSelector, WsStream},
};
use tidecurl_transport::{
  AsyncWsConnector, AsyncWsTransport, ResolvedWsConnectOptions, SyncWsConnector, SyncWsTransport,
  WsConnectOptions, WsFrame, WsOptionsError,
};
#[cfg(feature = "tokio-tungstenite")]
use tidecurl_transport::{TokioTungsteniteConnector, TokioTungsteniteTransport};
#[cfg(feature = "tungstenite")]
use tidecurl_transport::{TungsteniteConnector, TungsteniteTransport};
use vitrina::View;

use crate::http::system_time_ms;

/// Error returned by [`SyncWsClient`] and [`AsyncWsClient`].
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsClientError<E> {
  /// GRVT endpoint configuration validation failed.
  #[error("invalid GRVT endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// WebSocket connection option validation failed.
  #[error("invalid WebSocket connection options: {0}")]
  Options(#[from] WsOptionsError),

  /// An authenticated Trade WebSocket connection was requested without active session credentials
  /// (`gravity` cookie + `X-Grvt-Account-Id`).
  #[error("missing or expired GRVT session credentials")]
  MissingSession,

  /// A GRVT WebSocket protocol encode, decode, or JSON-RPC error occurred.
  #[error("GRVT WebSocket protocol error: {0}")]
  Protocol(#[from] WsProtocolError),

  /// The backing WebSocket transport failed.
  #[error("WebSocket transport failed: {0}")]
  Transport(#[source] E),

  /// The server did not respond within the configured heartbeat pong timeout; reconnect required.
  #[error("WebSocket heartbeat pong timed out; reconnect required")]
  HeartbeatTimeout,

  /// The WebSocket stream closed cleanly or reached EOF.
  #[error("WebSocket connection closed")]
  Closed,
}

/// Logical GRVT WebSocket endpoint targeted by [`WsClientOptions`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[non_exhaustive]
pub enum WsEndpoint {
  /// Public Market Data `/ws/full` endpoint (`wss://market-data.grvt.io/ws/full`).
  #[default]
  #[view(str = "market-data-ws")]
  MarketDataFull,
  /// Authenticated Trade Data `/ws/full` endpoint (`wss://trades.grvt.io/ws/full`).
  #[view(str = "trades-ws")]
  TradesFull,
  /// Compact public Market Data `/ws/lite` endpoint (`wss://market-data.grvt.io/ws/lite`).
  #[view(str = "market-data-lite-ws")]
  MarketDataLite,
  /// Compact authenticated Trade Data `/ws/lite` endpoint (`wss://trades.grvt.io/ws/lite`).
  #[view(str = "trades-lite-ws")]
  TradesLite,
}

impl WsEndpoint {
  /// Maps this WebSocket target to its corresponding [`EndpointHost`].
  #[inline]
  pub const fn host(self) -> EndpointHost {
    match self {
      Self::MarketDataFull => EndpointHost::MarketDataWs,
      Self::TradesFull => EndpointHost::TradesWs,
      Self::MarketDataLite => EndpointHost::MarketDataLiteWs,
      Self::TradesLite => EndpointHost::TradesLiteWs,
    }
  }

  /// Returns `true` if this WebSocket endpoint requires `Cookie: gravity=...` and
  /// `X-Grvt-Account-Id` handshake headers (`TradesFull` or `TradesLite`).
  #[inline]
  pub const fn requires_session(self) -> bool {
    matches!(self, Self::TradesFull | Self::TradesLite)
  }
}

/// Configuration bundle for connecting a [`SyncWsClient`] or [`AsyncWsClient`] to GRVT's Market
/// Data or Trade Data WebSocket endpoints.
///
/// [`SessionCredentials`] redacts `gravity_cookie` in `Debug` output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WsClientOptions {
  endpoints: EndpointOptions,
  endpoint: WsEndpoint,
  connect: WsConnectOptions,
  session_config: WsSessionConfig,
  session: Option<SessionCredentials>,
}

impl Default for WsClientOptions {
  #[inline]
  fn default() -> Self {
    Self::mainnet()
  }
}

impl WsClientOptions {
  /// Creates WebSocket client options targeting GRVT Mainnet public Market Data (`/ws/full`).
  #[inline]
  pub fn mainnet() -> Self {
    Self::official(Environment::Mainnet)
  }

  /// Creates WebSocket client options targeting GRVT Testnet public Market Data (`/ws/full`).
  #[inline]
  pub fn testnet() -> Self {
    Self::official(Environment::Testnet)
  }

  /// Creates WebSocket client options targeting `environment` public Market Data (`/ws/full`).
  #[inline]
  pub fn official(environment: Environment) -> Self {
    Self {
      endpoints: EndpointOptions::official(environment),
      endpoint: WsEndpoint::MarketDataFull,
      connect: WsConnectOptions::new(EndpointHost::MarketDataWs.default_url(environment)),
      session_config: WsSessionConfig::default(),
      session: None,
    }
  }

  /// Creates WebSocket client options targeting `environment` authenticated Trade Data
  /// (`/ws/full`) with `session` credentials.
  #[inline]
  pub fn trades(environment: Environment, session: SessionCredentials) -> Self {
    Self {
      endpoints: EndpointOptions::official(environment),
      endpoint: WsEndpoint::TradesFull,
      connect: WsConnectOptions::new(EndpointHost::TradesWs.default_url(environment)),
      session_config: WsSessionConfig::default(),
      session: Some(session),
    }
  }

  /// Replaces the GRVT endpoint overrides.
  #[must_use]
  #[inline]
  pub fn with_endpoints(mut self, endpoints: EndpointOptions) -> Self {
    self.endpoints = endpoints;
    self
  }

  /// Selects which GRVT WebSocket endpoint (`MarketDataFull`, `TradesFull`, `MarketDataLite`, or
  /// `TradesLite`) this connection targets.
  #[must_use]
  #[inline]
  pub const fn with_endpoint(mut self, endpoint: WsEndpoint) -> Self {
    self.endpoint = endpoint;
    self
  }

  /// Replaces the underlying [`WsConnectOptions`] (timeouts, extra headers, reconnect policy).
  ///
  /// The target URL and any Trade WS session headers are populated during
  /// [`resolve`](Self::resolve).
  #[must_use]
  #[inline]
  pub fn with_connect_options(mut self, connect: WsConnectOptions) -> Self {
    self.connect = connect;
    self
  }

  /// Replaces the Sans-I/O [`WsSessionConfig`].
  #[must_use]
  #[inline]
  pub const fn with_session_config(mut self, session_config: WsSessionConfig) -> Self {
    self.session_config = session_config;
    self
  }

  /// Attaches authenticated GRVT [`SessionCredentials`] for Trade Data WebSocket handshakes.
  #[must_use]
  #[inline]
  pub fn with_session(mut self, session: SessionCredentials) -> Self {
    self.session = Some(session);
    self
  }

  /// Attaches optional authenticated GRVT [`SessionCredentials`].
  #[must_use]
  #[inline]
  pub fn with_opt_session(mut self, session: Option<SessionCredentials>) -> Self {
    self.session = session;
    self
  }

  /// Returns the endpoint overrides.
  #[inline]
  pub const fn endpoints(&self) -> &EndpointOptions {
    &self.endpoints
  }

  /// Returns the selected [`WsEndpoint`].
  #[inline]
  pub const fn endpoint(&self) -> WsEndpoint {
    self.endpoint
  }

  /// Returns the base transport connection options.
  #[inline]
  pub const fn connect_options(&self) -> &WsConnectOptions {
    &self.connect
  }

  /// Returns the Sans-I/O session configuration.
  #[inline]
  pub const fn session_config(&self) -> WsSessionConfig {
    self.session_config
  }

  /// Returns the configured [`SessionCredentials`], if any.
  #[inline]
  pub const fn session(&self) -> Option<&SessionCredentials> {
    self.session.as_ref()
  }

  /// Validates endpoints, session credentials (for Trade WS targets), and transport connection
  /// options into resolved descriptors.
  pub fn resolve(
    &self,
  ) -> Result<
    (Endpoints, ResolvedWsConnectOptions, WsSessionConfig),
    WsClientError<core::convert::Infallible>,
  > {
    resolve_for_connect(self)
  }
}

/// Builds validated [`ResolvedWsConnectOptions`] targeting `endpoint` on `endpoints`, attaching
/// redacted `Cookie: gravity=...` and `X-Grvt-Account-Id` handshake headers when `endpoint` is an
/// authenticated Trade WebSocket and `session` is provided.
///
/// Public Market Data endpoints never receive session cookies even if `session` is `Some`.
pub fn build_connect_options(
  endpoints: &Endpoints,
  endpoint: WsEndpoint,
  base: &WsConnectOptions,
  session: Option<&SessionAuthHeaders>,
) -> Result<ResolvedWsConnectOptions, WsOptionsError> {
  let url = endpoints.base_url_for(endpoint.host());
  let mut opts = base.clone().with_url(url);
  if endpoint.requires_session()
    && let Some(auth) = session
  {
    opts = opts
      .try_with_sensitive_header(COOKIE_HEADER, auth.cookie_header_value())?
      .try_with_header(X_GRVT_ACCOUNT_ID_HEADER, auth.account_id().as_str())?;
  }
  opts.resolve()
}

fn resolve_for_connect<E>(
  options: &WsClientOptions,
) -> Result<(Endpoints, ResolvedWsConnectOptions, WsSessionConfig), WsClientError<E>> {
  let endpoints = options.endpoints.resolve()?;
  let auth = if options.endpoint.requires_session() {
    let creds = options
      .session
      .as_ref()
      .filter(|c| !c.is_expired(system_time_ms()))
      .ok_or(WsClientError::MissingSession)?;
    Some(SessionAuthHeaders::from_credentials(creds))
  } else {
    None
  };
  let resolved = build_connect_options(
    &endpoints,
    options.endpoint,
    &options.connect,
    auth.as_ref(),
  )?;
  Ok((endpoints, resolved, options.session_config))
}

#[inline]
fn elapsed_ms(started_at: Instant) -> u64 {
  u64::try_from(started_at.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn text_from_bytes(bytes: Vec<u8>) -> Result<String, WsProtocolError> {
  String::from_utf8(bytes).map_err(|_| {
    WsProtocolError::Decode(DecodeError::InvalidUtf8(Utf8Bytes::from_static(
      "non-UTF-8 WebSocket frame",
    )))
  })
}

fn compute_timeout_delay(
  session: &WsSession,
  started_at: Instant,
  last_activity_ms: u64,
  awaiting_pong_since_ms: Option<u64>,
) -> Option<Duration> {
  if !session.is_connected() {
    return None;
  }
  let hb = session.config().heartbeat();
  let deadline_ms = if let Some(sent_at) = awaiting_pong_since_ms {
    sent_at.saturating_add(hb.pong_timeout_ms())
  } else if hb.ping_interval_ms() > 0 {
    last_activity_ms.saturating_add(hb.ping_interval_ms())
  } else {
    return None;
  };
  let now_ms = elapsed_ms(started_at);
  Some(Duration::from_millis(deadline_ms.saturating_sub(now_ms)))
}

/// Synchronous GRVT JSON-RPC 2.0 WebSocket client driving [`WsSession`] over any
/// [`SyncWsTransport`].
#[derive(Debug)]
pub struct SyncWsClient<T> {
  endpoints: Endpoints,
  endpoint: WsEndpoint,
  session: WsSession,
  transport: T,
  started_at: Instant,
  last_activity_ms: u64,
  awaiting_pong_since_ms: Option<u64>,
}

impl<T> SyncWsClient<T> {
  /// Returns the resolved GRVT [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns the connected [`WsEndpoint`].
  #[inline]
  pub const fn endpoint(&self) -> WsEndpoint {
    self.endpoint
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsSession`].
  #[inline]
  pub const fn session(&self) -> &WsSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsSession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Returns the duration until the next heartbeat ping or pong timeout deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    compute_timeout_delay(
      &self.session,
      self.started_at,
      self.last_activity_ms,
      self.awaiting_pong_since_ms,
    )
  }

  #[inline]
  fn record_activity(&mut self, now_ms: u64) {
    self.last_activity_ms = now_ms;
    self.awaiting_pong_since_ms = None;
  }
}

impl<T: SyncWsTransport> SyncWsClient<T> {
  /// Establishes a synchronous GRVT WebSocket connection using `connector` and `options`.
  ///
  /// Transitions [`WsSession`] to connected (queuing [`WsEvent::Connected`] for the first
  /// [`next_event`](Self::next_event) call) and flushes any initial outbound actions.
  pub fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: SyncWsConnector<Transport = T>,
  {
    let (endpoints, resolved, session_cfg) = resolve_for_connect(options)?;
    let transport = connector
      .connect(&resolved)
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    let mut session = WsSession::new(session_cfg);
    session.on_connected(0, &DefaultJsonCodec::default())?;
    let mut client = Self {
      endpoints,
      endpoint: options.endpoint,
      session,
      transport,
      started_at,
      last_activity_ms: 0,
      awaiting_pong_since_ms: None,
    };
    client.flush_outbound()?;
    Ok(client)
  }

  /// Flushes all pending outbound frames from [`WsSession`] through the transport.
  ///
  /// Returns [`WsClientError::HeartbeatTimeout`] if the session signals [`WsOutbound::Reconnect`].
  pub fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          self
            .transport
            .send_frame(WsFrame::Text(text.as_str().to_owned()))
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::SendPing => {
          self.awaiting_pong_since_ms = Some(elapsed_ms(self.started_at));
          self
            .transport
            .send_frame(WsFrame::Ping(Vec::new()))
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.session.on_disconnected();
          self.awaiting_pong_since_ms = None;
          return Err(WsClientError::HeartbeatTimeout);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Registers selectors on `stream` and flushes the outbound JSON-RPC `"subscribe"` request.
  pub fn subscribe(
    &mut self,
    stream: WsStream,
    selectors: impl IntoIterator<Item = WsSelector>,
  ) -> Result<Option<WsJsonRpcId>, WsClientError<T::Error>> {
    let id = self
      .session
      .subscribe(stream, selectors, &DefaultJsonCodec::default())?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Removes selectors on `stream` and flushes the outbound JSON-RPC `"unsubscribe"` request.
  pub fn unsubscribe(
    &mut self,
    stream: WsStream,
    selectors: impl IntoIterator<Item = WsSelector>,
  ) -> Result<Option<WsJsonRpcId>, WsClientError<T::Error>> {
    let id = self
      .session
      .unsubscribe(stream, selectors, &DefaultJsonCodec::default())?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Sends a Trade WS JSON-RPC `"v1/create_order"` frame and returns its correlation ID.
  pub fn send_create_order(
    &mut self,
    request: CreateOrderRequest,
  ) -> Result<WsJsonRpcId, WsClientError<T::Error>> {
    let id = self
      .session
      .send_create_order(request, &DefaultJsonCodec::default())?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Sends a Trade WS JSON-RPC `"v1/cancel_order"` frame and returns its correlation ID.
  pub fn send_cancel_order(
    &mut self,
    request: CancelOrderRequest,
  ) -> Result<WsJsonRpcId, WsClientError<T::Error>> {
    let id = self
      .session
      .send_cancel_order(request, &DefaultJsonCodec::default())?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Sends a Trade WS JSON-RPC `"v1/cancel_all_orders"` frame and returns its correlation ID.
  pub fn send_cancel_all_orders(
    &mut self,
    request: CancelAllOrdersRequest,
  ) -> Result<WsJsonRpcId, WsClientError<T::Error>> {
    let id = self
      .session
      .send_cancel_all_orders(request, &DefaultJsonCodec::default())?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Sends a Trade WS JSON-RPC `"v1/cancel_on_disconnect"` frame and returns its correlation ID.
  pub fn send_cancel_on_disconnect(
    &mut self,
    request: CancelOnDisconnectRequest,
  ) -> Result<WsJsonRpcId, WsClientError<T::Error>> {
    let id = self
      .session
      .send_cancel_on_disconnect(request, &DefaultJsonCodec::default())?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Advances heartbeat timers, flushes outbound actions, and waits up to `read_timeout` for the
  /// next application-level [`WsEvent`].
  ///
  /// Returns `Ok(None)` when `read_timeout` (or a heartbeat tick) elapses without an event ready.
  /// Automatically replies to RFC 6455 Ping frames.
  pub fn next_event(
    &mut self,
    read_timeout: Option<Duration>,
  ) -> Result<Option<WsEvent>, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.session.poll_event() {
        return Ok(Some(ev));
      }
      self.session.tick(elapsed_ms(self.started_at));
      self.flush_outbound()?;

      let effective_timeout = match (read_timeout, self.next_timeout_delay()) {
        (Some(user), Some(session)) => Some(user.min(session)),
        (Some(user), None) => Some(user),
        (None, Some(session)) => Some(session),
        (None, None) => None,
      };

      match self
        .transport
        .read_frame(effective_timeout)
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self
            .session
            .on_text(&text, now, &DefaultJsonCodec::default())?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self
            .session
            .on_text(&text, now, &DefaultJsonCodec::default())?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Ping(payload)) => {
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self.session.on_ping(payload, now);
          self.flush_outbound()?;
        }
        Some(WsFrame::Pong(_)) => {
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self.session.on_pong(now);
        }
        Some(WsFrame::Close) => {
          self.session.on_disconnected();
          self.awaiting_pong_since_ms = None;
          return Err(WsClientError::Closed);
        }
        None => {
          self.session.tick(elapsed_ms(self.started_at));
          self.flush_outbound()?;
          return Ok(None);
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake.
  pub fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self.awaiting_pong_since_ms = None;
    self.transport.close().map_err(WsClientError::Transport)
  }
}

/// Asynchronous GRVT JSON-RPC 2.0 WebSocket client driving [`WsSession`] over any
/// [`AsyncWsTransport`].
#[derive(Debug)]
pub struct AsyncWsClient<T> {
  endpoints: Endpoints,
  endpoint: WsEndpoint,
  session: WsSession,
  transport: T,
  started_at: Instant,
  last_activity_ms: u64,
  awaiting_pong_since_ms: Option<u64>,
}

impl<T> AsyncWsClient<T> {
  /// Returns the resolved GRVT [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns the connected [`WsEndpoint`].
  #[inline]
  pub const fn endpoint(&self) -> WsEndpoint {
    self.endpoint
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsSession`].
  #[inline]
  pub const fn session(&self) -> &WsSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsSession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Returns the duration until the next heartbeat ping or pong timeout deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    compute_timeout_delay(
      &self.session,
      self.started_at,
      self.last_activity_ms,
      self.awaiting_pong_since_ms,
    )
  }

  #[inline]
  fn record_activity(&mut self, now_ms: u64) {
    self.last_activity_ms = now_ms;
    self.awaiting_pong_since_ms = None;
  }
}

impl<T: AsyncWsTransport> AsyncWsClient<T> {
  /// Establishes an asynchronous GRVT WebSocket connection using `connector` and `options`.
  ///
  /// Transitions [`WsSession`] to connected (queuing [`WsEvent::Connected`] for the first
  /// [`next_event`](Self::next_event) call) and flushes any initial outbound actions.
  pub async fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: AsyncWsConnector<Transport = T>,
  {
    let (endpoints, resolved, session_cfg) = resolve_for_connect(options)?;
    let transport = connector
      .connect(&resolved)
      .await
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    let mut session = WsSession::new(session_cfg);
    session.on_connected(0, &DefaultJsonCodec::default())?;
    let mut client = Self {
      endpoints,
      endpoint: options.endpoint,
      session,
      transport,
      started_at,
      last_activity_ms: 0,
      awaiting_pong_since_ms: None,
    };
    client.flush_outbound().await?;
    Ok(client)
  }

  /// Flushes all pending outbound frames from [`WsSession`] through the transport asynchronously.
  ///
  /// Returns [`WsClientError::HeartbeatTimeout`] if the session signals [`WsOutbound::Reconnect`].
  pub async fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          self
            .transport
            .send_frame(WsFrame::Text(text.as_str().to_owned()))
            .await
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::SendPing => {
          self.awaiting_pong_since_ms = Some(elapsed_ms(self.started_at));
          self
            .transport
            .send_frame(WsFrame::Ping(Vec::new()))
            .await
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          self
            .transport
            .send_frame(WsFrame::Pong(payload))
            .await
            .map_err(WsClientError::Transport)?;
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.session.on_disconnected();
          self.awaiting_pong_since_ms = None;
          return Err(WsClientError::HeartbeatTimeout);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Advances heartbeat timers to the current monotonic clock and flushes any scheduled Ping
  /// frame.
  ///
  /// Returns the number of outbound frames flushed, or [`WsClientError::HeartbeatTimeout`] if the
  /// server did not respond within the configured pong timeout.
  pub async fn tick_timeout(&mut self) -> Result<usize, WsClientError<T::Error>> {
    self.session.tick(elapsed_ms(self.started_at));
    self.flush_outbound().await
  }

  /// Registers selectors on `stream` and flushes the outbound JSON-RPC `"subscribe"` request
  /// asynchronously.
  pub async fn subscribe(
    &mut self,
    stream: WsStream,
    selectors: impl IntoIterator<Item = WsSelector>,
  ) -> Result<Option<WsJsonRpcId>, WsClientError<T::Error>> {
    let id = self
      .session
      .subscribe(stream, selectors, &DefaultJsonCodec::default())?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Removes selectors on `stream` and flushes the outbound JSON-RPC `"unsubscribe"` request
  /// asynchronously.
  pub async fn unsubscribe(
    &mut self,
    stream: WsStream,
    selectors: impl IntoIterator<Item = WsSelector>,
  ) -> Result<Option<WsJsonRpcId>, WsClientError<T::Error>> {
    let id = self
      .session
      .unsubscribe(stream, selectors, &DefaultJsonCodec::default())?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Sends a Trade WS JSON-RPC `"v1/create_order"` frame asynchronously and returns its
  /// correlation ID.
  pub async fn send_create_order(
    &mut self,
    request: CreateOrderRequest,
  ) -> Result<WsJsonRpcId, WsClientError<T::Error>> {
    let id = self
      .session
      .send_create_order(request, &DefaultJsonCodec::default())?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Sends a Trade WS JSON-RPC `"v1/cancel_order"` frame asynchronously and returns its
  /// correlation ID.
  pub async fn send_cancel_order(
    &mut self,
    request: CancelOrderRequest,
  ) -> Result<WsJsonRpcId, WsClientError<T::Error>> {
    let id = self
      .session
      .send_cancel_order(request, &DefaultJsonCodec::default())?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Sends a Trade WS JSON-RPC `"v1/cancel_all_orders"` frame asynchronously and returns its
  /// correlation ID.
  pub async fn send_cancel_all_orders(
    &mut self,
    request: CancelAllOrdersRequest,
  ) -> Result<WsJsonRpcId, WsClientError<T::Error>> {
    let id = self
      .session
      .send_cancel_all_orders(request, &DefaultJsonCodec::default())?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Sends a Trade WS JSON-RPC `"v1/cancel_on_disconnect"` frame asynchronously and returns its
  /// correlation ID.
  pub async fn send_cancel_on_disconnect(
    &mut self,
    request: CancelOnDisconnectRequest,
  ) -> Result<WsJsonRpcId, WsClientError<T::Error>> {
    let id = self
      .session
      .send_cancel_on_disconnect(request, &DefaultJsonCodec::default())?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Awaits the next application-level [`WsEvent`], automatically replying to RFC 6455 Ping
  /// frames.
  pub async fn next_event(&mut self) -> Result<WsEvent, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.session.poll_event() {
        return Ok(ev);
      }
      self.tick_timeout().await?;
      match self
        .transport
        .read_frame()
        .await
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self
            .session
            .on_text(&text, now, &DefaultJsonCodec::default())?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self
            .session
            .on_text(&text, now, &DefaultJsonCodec::default())?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Ping(payload)) => {
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self.session.on_ping(payload, now);
          self.flush_outbound().await?;
        }
        Some(WsFrame::Pong(_)) => {
          let now = elapsed_ms(self.started_at);
          self.record_activity(now);
          self.session.on_pong(now);
        }
        Some(WsFrame::Close) | None => {
          self.session.on_disconnected();
          self.awaiting_pong_since_ms = None;
          return Err(WsClientError::Closed);
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake asynchronously.
  pub async fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self.awaiting_pong_since_ms = None;
    self
      .transport
      .close()
      .await
      .map_err(WsClientError::Transport)
  }
}

/// Blocking GRVT WebSocket client backed by [`tidecurl_transport::TungsteniteTransport`].
#[cfg(feature = "tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tungstenite", feature = "serde")))
)]
pub type TungsteniteWsClient = SyncWsClient<TungsteniteTransport>;

#[cfg(feature = "tungstenite")]
impl TungsteniteWsClient {
  /// Connects synchronously to a GRVT WebSocket endpoint using `tungstenite` and the shared
  /// default `rustls` configuration.
  pub fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TungsteniteTransport as SyncWsTransport>::Error>> {
    let connector = TungsteniteConnector::new();
    Self::connect(&connector, options)
  }
}

/// Asynchronous GRVT WebSocket client backed by [`tidecurl_transport::TokioTungsteniteTransport`].
#[cfg(feature = "tokio-tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tokio-tungstenite", feature = "serde")))
)]
pub type TokioTungsteniteWsClient = AsyncWsClient<TokioTungsteniteTransport>;

#[cfg(feature = "tokio-tungstenite")]
impl TokioTungsteniteWsClient {
  /// Connects asynchronously to a GRVT WebSocket endpoint using `tokio-tungstenite` and the shared
  /// default `rustls` configuration.
  pub async fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TokioTungsteniteTransport as AsyncWsTransport>::Error>> {
    let connector = TokioTungsteniteConnector::new();
    Self::connect(&connector, options).await
  }
}
