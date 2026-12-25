//! Synchronous and asynchronous HTTP clients for GRVT's Edge, Market Data, and Trade Data REST
//! APIs built on [`tidecurl_transport`] and [`grvtcurl_proto`].

use std::time::{SystemTime, UNIX_EPOCH};

use grvtcurl_proto::{
  CookieSessionTracker, DecodeError, EncodeError, EncodedRequest, EndpointConfigError,
  EndpointOptions, Endpoints, Environment, GrvtResponseHeaders, SessionAuthHeaders,
  network::{COOKIE_HEADER, DEFAULT_SESSION_TTL_MS, X_GRVT_ACCOUNT_ID_HEADER},
  parse_session_headers,
};
#[cfg(feature = "serde")]
use grvtcurl_proto::{
  DefaultJsonCodec, HttpOperation, JsonCodec,
  http::auth::{ApiKeyLogin, WalletLogin},
};
#[cfg(feature = "serde")]
use grvtcurl_types::rest::auth::{ApiKeyLoginRequest, WalletLoginRequest};
use grvtcurl_types::{TimestampMs, rest::auth::SessionCredentials};
pub use tidecurl_transport::FailedResponse;
#[cfg(any(feature = "ureq", feature = "reqwest"))]
use tidecurl_transport::HttpClientOptions;
#[cfg(feature = "reqwest")]
use tidecurl_transport::ReqwestTransport;
#[cfg(feature = "ureq")]
use tidecurl_transport::UreqTransport;
#[cfg(feature = "serde")]
use tidecurl_transport::http_types::Response;
use tidecurl_transport::{
  AsyncHttpTransport, HttpOptionsError, RawHttpRequest, RawHttpResponse, SyncHttpTransport,
  http_types::{HeaderMap, header::CONTENT_TYPE},
};
use vitrina::View;

#[inline]
pub(crate) fn system_time_ms() -> TimestampMs {
  let ms = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
  TimestampMs::new(ms)
}

/// Error returned by [`SyncHttpClient`] and [`AsyncHttpClient`].
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum HttpClientError<E> {
  /// GRVT endpoint configuration validation failed.
  #[error("invalid GRVT endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// HTTP transport option or header validation failed.
  #[error("invalid HTTP client options or header: {0}")]
  Options(#[from] HttpOptionsError),

  /// Encoding the GRVT HTTP operation failed before any network I/O.
  #[error("failed to encode GRVT HTTP request: {0}")]
  Encode(#[from] EncodeError),

  /// An authenticated GRVT operation was executed without active session credentials
  /// (`gravity` cookie + `X-Grvt-Account-Id`).
  #[error("missing or expired GRVT session credentials")]
  MissingSession,

  /// The backing HTTP transport failed (DNS, TCP, TLS, timeout, or I/O error).
  #[error("HTTP transport failed: {0}")]
  Transport(#[source] E),

  /// Decoding the HTTP response status, headers, or body failed, retaining the full
  /// [`RawHttpResponse`] inside [`FailedResponse`].
  #[error("failed to decode GRVT HTTP response: {0}")]
  Decode(#[from] FailedResponse<DecodeError>),
}

/// Converts a protocol-layer [`EncodedRequest`] into a wire-ready [`RawHttpRequest`] targeting
/// `endpoints`.
///
/// Routes the request to the host designated by [`EncodedRequest::host`] (`edge`, `market-data`,
/// or `trades`), sets `Content-Type` when a body is present, and attaches a redacted
/// `Cookie: gravity=...` header plus `X-Grvt-Account-Id` when `request` requires session
/// authentication and `session` is provided. Public requests never receive session cookies.
pub fn build_raw_request(
  endpoints: &Endpoints,
  request: &EncodedRequest,
  session: Option<&SessionAuthHeaders>,
) -> Result<RawHttpRequest, HttpOptionsError> {
  let method = request.method();
  let url = endpoints.resolve_url(request.host(), request.path());
  let body = request.body().clone();
  let content_type = body.content_type();

  let mut raw = RawHttpRequest::new(method, url.as_str()).with_body(body);
  if let Some(ct) = content_type {
    raw = raw.try_with_header(CONTENT_TYPE.as_str(), ct)?;
  }
  if request.requires_session_headers()
    && let Some(auth) = session
  {
    raw = raw
      .try_with_sensitive_header(COOKIE_HEADER, auth.cookie_header_value())?
      .try_with_header(X_GRVT_ACCOUNT_ID_HEADER, auth.account_id().as_str())?;
  }
  Ok(raw)
}

/// Extracts [`SessionCredentials`] (`gravity` cookie + `X-Grvt-Account-Id` + expiry) from Edge
/// login HTTP response headers using [`parse_session_headers`].
pub fn parse_session_response(
  headers: &HeaderMap,
  now: TimestampMs,
) -> Result<SessionCredentials, DecodeError> {
  let iter = headers
    .iter()
    .filter_map(|(name, value)| value.to_str().ok().map(|v| (name.as_str(), v)));
  parse_session_headers(iter, now, DEFAULT_SESSION_TTL_MS)
}

/// Parses GRVT rate-limit headers (`Retry-After`, `X-RateLimit-Remaining`, `X-RateLimit-Reset`)
/// from HTTP response headers into [`GrvtResponseHeaders`].
pub fn parse_rate_limit_headers(headers: &HeaderMap) -> GrvtResponseHeaders {
  let iter = headers
    .iter()
    .filter_map(|(name, value)| value.to_str().ok().map(|v| (name.as_str(), v)));
  GrvtResponseHeaders::parse(iter)
}

/// Synchronous GRVT HTTP client backed by any [`SyncHttpTransport`].
#[derive(Debug, Clone)]
pub struct SyncHttpClient<T> {
  endpoints: Endpoints,
  session: CookieSessionTracker,
  transport: T,
}

impl<T> SyncHttpClient<T> {
  /// Constructs a client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      session: CookieSessionTracker::new(),
      transport,
    }
  }

  /// Constructs a client targeting the official URLs of `environment` using `transport`.
  #[inline]
  pub fn official(environment: Environment, transport: T) -> Self {
    Self::new(Endpoints::for_environment(environment), transport)
  }

  /// Validates `options` and constructs a client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Attaches authenticated GRVT [`SessionCredentials`] (`gravity` cookie + `X-Grvt-Account-Id`)
  /// used automatically by Trade Data operations.
  #[must_use]
  #[inline]
  pub fn with_session(mut self, credentials: SessionCredentials) -> Self {
    self.session.update(credentials);
    self
  }

  /// Attaches optional authenticated GRVT [`SessionCredentials`], clearing any existing session
  /// when `None`.
  #[must_use]
  #[inline]
  pub fn with_opt_session(mut self, credentials: Option<SessionCredentials>) -> Self {
    match credentials {
      Some(creds) => self.session.update(creds),
      None => self.session.invalidate(),
    }
    self
  }

  /// Replaces the underlying [`CookieSessionTracker`] (for example to customize the proactive
  /// refresh lead window).
  #[must_use]
  #[inline]
  pub fn with_session_tracker(mut self, session: CookieSessionTracker) -> Self {
    self.session = session;
    self
  }

  /// Replaces the active [`SessionCredentials`] in place.
  #[inline]
  pub fn set_session(&mut self, credentials: SessionCredentials) {
    self.session.update(credentials);
  }

  /// Clears any stored [`SessionCredentials`].
  #[inline]
  pub fn clear_session(&mut self) {
    self.session.invalidate();
  }

  /// Returns the validated GRVT [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the [`CookieSessionTracker`].
  #[inline]
  pub const fn session(&self) -> &CookieSessionTracker {
    &self.session
  }

  /// Returns a mutable reference to the [`CookieSessionTracker`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut CookieSessionTracker {
    &mut self.session
  }

  /// Returns active [`SessionAuthHeaders`] at the current wall-clock time, or `None` if no
  /// session is set or the stored cookie has expired.
  #[inline]
  pub fn session_headers(&self) -> Option<SessionAuthHeaders> {
    self.session.auth_headers(system_time_ms())
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }
}

impl<T: SyncHttpTransport> SyncHttpClient<T> {
  /// Dispatches an already-encoded [`EncodedRequest`] synchronously and returns the raw response.
  ///
  /// Automatically attaches `Cookie: gravity=...` and `X-Grvt-Account-Id` when `request` requires
  /// session authentication. Returns [`HttpClientError::MissingSession`] before performing I/O if
  /// no non-expired session credentials are stored.
  pub fn send_encoded(
    &self,
    request: &EncodedRequest,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let auth = if request.requires_session_headers() {
      Some(
        self
          .session_headers()
          .ok_or(HttpClientError::MissingSession)?,
      )
    } else {
      None
    };
    let raw = build_raw_request(&self.endpoints, request, auth.as_ref())?;
    self.transport.send(raw).map_err(HttpClientError::Transport)
  }

  /// Encodes, transmits, and decodes a typed [`HttpOperation`] using the default JSON codec,
  /// returning the full HTTP [`Response`] carrying [`Op::Response`](HttpOperation::Response).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self.execute_with_codec(operation, &DefaultJsonCodec::default())
  }

  /// Encodes, transmits, and decodes a typed [`HttpOperation`] using a custom [`JsonCodec`],
  /// returning the full HTTP [`Response`] carrying [`Op::Response`](HttpOperation::Response).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    let response = self.send_encoded(&encoded)?;
    Ok(response.decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))?)
  }

  /// Authenticates against `POST /auth/api_key/login` on `edge.grvt.io`, parses the returned
  /// `Set-Cookie: gravity=...` and `X-Grvt-Account-Id` headers, updates this client's session
  /// tracker, and returns the full HTTP [`Response`] carrying the resulting [`SessionCredentials`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn login_api_key(
    &mut self,
    request: ApiKeyLoginRequest,
  ) -> Result<Response<SessionCredentials>, HttpClientError<T::Error>> {
    self.execute_login(&ApiKeyLogin::new(request))
  }

  /// Authenticates against `POST /auth/wallet/login` on `edge.grvt.io`, parses the returned
  /// `Set-Cookie: gravity=...` and `X-Grvt-Account-Id` headers, updates this client's session
  /// tracker, and returns the full HTTP [`Response`] carrying the resulting [`SessionCredentials`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn login_wallet(
    &mut self,
    request: WalletLoginRequest,
  ) -> Result<Response<SessionCredentials>, HttpClientError<T::Error>> {
    self.execute_login(&WalletLogin::new(request))
  }

  #[cfg(feature = "serde")]
  fn execute_login<Op: HttpOperation>(
    &mut self,
    operation: &Op,
  ) -> Result<Response<SessionCredentials>, HttpClientError<T::Error>> {
    let codec = DefaultJsonCodec::default();
    let encoded = operation.encode(&codec)?;
    let response = self.send_encoded(&encoded)?;
    let decoded = response.decode_with(|raw| {
      let _ = operation.decode(raw.status_code(), raw.body(), &codec)?;
      parse_session_response(raw.headers(), system_time_ms())
    })?;
    self.session.update(decoded.body().clone());
    Ok(decoded)
  }
}

/// Asynchronous GRVT HTTP client backed by any [`AsyncHttpTransport`].
#[derive(Debug, Clone)]
pub struct AsyncHttpClient<T> {
  endpoints: Endpoints,
  session: CookieSessionTracker,
  transport: T,
}

impl<T> AsyncHttpClient<T> {
  /// Constructs an async client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      session: CookieSessionTracker::new(),
      transport,
    }
  }

  /// Constructs an async client targeting the official URLs of `environment` using `transport`.
  #[inline]
  pub fn official(environment: Environment, transport: T) -> Self {
    Self::new(Endpoints::for_environment(environment), transport)
  }

  /// Validates `options` and constructs an async client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Attaches authenticated GRVT [`SessionCredentials`] (`gravity` cookie + `X-Grvt-Account-Id`)
  /// used automatically by Trade Data operations.
  #[must_use]
  #[inline]
  pub fn with_session(mut self, credentials: SessionCredentials) -> Self {
    self.session.update(credentials);
    self
  }

  /// Attaches optional authenticated GRVT [`SessionCredentials`], clearing any existing session
  /// when `None`.
  #[must_use]
  #[inline]
  pub fn with_opt_session(mut self, credentials: Option<SessionCredentials>) -> Self {
    match credentials {
      Some(creds) => self.session.update(creds),
      None => self.session.invalidate(),
    }
    self
  }

  /// Replaces the underlying [`CookieSessionTracker`] (for example to customize the proactive
  /// refresh lead window).
  #[must_use]
  #[inline]
  pub fn with_session_tracker(mut self, session: CookieSessionTracker) -> Self {
    self.session = session;
    self
  }

  /// Replaces the active [`SessionCredentials`] in place.
  #[inline]
  pub fn set_session(&mut self, credentials: SessionCredentials) {
    self.session.update(credentials);
  }

  /// Clears any stored [`SessionCredentials`].
  #[inline]
  pub fn clear_session(&mut self) {
    self.session.invalidate();
  }

  /// Returns the validated GRVT [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the [`CookieSessionTracker`].
  #[inline]
  pub const fn session(&self) -> &CookieSessionTracker {
    &self.session
  }

  /// Returns a mutable reference to the [`CookieSessionTracker`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut CookieSessionTracker {
    &mut self.session
  }

  /// Returns active [`SessionAuthHeaders`] at the current wall-clock time, or `None` if no
  /// session is set or the stored cookie has expired.
  #[inline]
  pub fn session_headers(&self) -> Option<SessionAuthHeaders> {
    self.session.auth_headers(system_time_ms())
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }
}

impl<T: AsyncHttpTransport> AsyncHttpClient<T> {
  /// Dispatches an already-encoded [`EncodedRequest`] asynchronously and returns the raw response.
  ///
  /// Automatically attaches `Cookie: gravity=...` and `X-Grvt-Account-Id` when `request` requires
  /// session authentication. Returns [`HttpClientError::MissingSession`] before performing I/O if
  /// no non-expired session credentials are stored.
  pub async fn send_encoded(
    &self,
    request: &EncodedRequest,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let auth = if request.requires_session_headers() {
      Some(
        self
          .session_headers()
          .ok_or(HttpClientError::MissingSession)?,
      )
    } else {
      None
    };
    let raw = build_raw_request(&self.endpoints, request, auth.as_ref())?;
    self
      .transport
      .send(raw)
      .await
      .map_err(HttpClientError::Transport)
  }

  /// Encodes, transmits asynchronously, and decodes a typed [`HttpOperation`] using the default
  /// JSON codec, returning the full HTTP [`Response`] carrying
  /// [`Op::Response`](HttpOperation::Response).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self
      .execute_with_codec(operation, &DefaultJsonCodec::default())
      .await
  }

  /// Encodes, transmits asynchronously, and decodes a typed [`HttpOperation`] using a custom
  /// [`JsonCodec`], returning the full HTTP [`Response`] carrying
  /// [`Op::Response`](HttpOperation::Response).
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    let response = self.send_encoded(&encoded).await?;
    Ok(response.decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))?)
  }

  /// Authenticates asynchronously against `POST /auth/api_key/login` on `edge.grvt.io`, parses the
  /// returned `Set-Cookie: gravity=...` and `X-Grvt-Account-Id` headers, updates this client's
  /// session tracker, and returns the full HTTP [`Response`] carrying the resulting
  /// [`SessionCredentials`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn login_api_key(
    &mut self,
    request: ApiKeyLoginRequest,
  ) -> Result<Response<SessionCredentials>, HttpClientError<T::Error>> {
    self.execute_login(&ApiKeyLogin::new(request)).await
  }

  /// Authenticates asynchronously against `POST /auth/wallet/login` on `edge.grvt.io`, parses the
  /// returned `Set-Cookie: gravity=...` and `X-Grvt-Account-Id` headers, updates this client's
  /// session tracker, and returns the full HTTP [`Response`] carrying the resulting
  /// [`SessionCredentials`].
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn login_wallet(
    &mut self,
    request: WalletLoginRequest,
  ) -> Result<Response<SessionCredentials>, HttpClientError<T::Error>> {
    self.execute_login(&WalletLogin::new(request)).await
  }

  #[cfg(feature = "serde")]
  async fn execute_login<Op: HttpOperation>(
    &mut self,
    operation: &Op,
  ) -> Result<Response<SessionCredentials>, HttpClientError<T::Error>> {
    let codec = DefaultJsonCodec::default();
    let encoded = operation.encode(&codec)?;
    let response = self.send_encoded(&encoded).await?;
    let decoded = response.decode_with(|raw| {
      let _ = operation.decode(raw.status_code(), raw.body(), &codec)?;
      parse_session_response(raw.headers(), system_time_ms())
    })?;
    self.session.update(decoded.body().clone());
    Ok(decoded)
  }
}

/// Blocking GRVT HTTP client backed by [`tidecurl_transport::UreqTransport`].
#[cfg(feature = "ureq")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "ureq"))))]
pub type UreqHttpClient = SyncHttpClient<UreqTransport>;

#[cfg(feature = "ureq")]
impl UreqHttpClient {
  /// Creates a blocking `ureq` client targeting GRVT Mainnet with default transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_environment(Environment::Mainnet)
  }

  /// Creates a blocking `ureq` client targeting GRVT Testnet with default transport settings.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_environment(Environment::Testnet)
  }

  /// Creates a blocking `ureq` client targeting `environment` with default transport settings.
  #[inline]
  pub fn for_environment(environment: Environment) -> Self {
    Self::official(environment, UreqTransport::new())
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `ureq` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let transport = UreqTransport::from_options(http)?;
    Ok(Self::new(endpoints, transport))
  }
}

/// Asynchronous GRVT HTTP client backed by [`tidecurl_transport::ReqwestTransport`].
#[cfg(feature = "reqwest")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "reqwest"))))]
pub type ReqwestHttpClient = AsyncHttpClient<ReqwestTransport>;

#[cfg(feature = "reqwest")]
impl ReqwestHttpClient {
  /// Creates an async `reqwest` client targeting GRVT Mainnet with default transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_environment(Environment::Mainnet)
  }

  /// Creates an async `reqwest` client targeting GRVT Testnet with default transport settings.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_environment(Environment::Testnet)
  }

  /// Creates an async `reqwest` client targeting `environment` with default transport settings.
  #[inline]
  pub fn for_environment(environment: Environment) -> Self {
    Self::official(environment, ReqwestTransport::new())
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `reqwest` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let transport = ReqwestTransport::from_options(http)?;
    Ok(Self::new(endpoints, transport))
  }
}
