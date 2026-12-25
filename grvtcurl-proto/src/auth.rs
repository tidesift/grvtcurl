//! GRVT `gravity` cookie + `X-Grvt-Account-Id` session tracking and zero-crypto EIP-712
//! (`Order`, `OrderWithBuilderFee`, `Transfer`, `WalletLogin`) signing seams.
//!
//! `grvtcurl-proto` intentionally carries no secp256k1 or Keccak-256 dependencies. Callers build
//! deterministic scaled EIP-712 payloads (`OrderSignPayload`, `TransferSignPayload`,
//! `WalletLoginSignPayload`) and plug in their cryptographic backend via [`GrvtSigner`].

use core::fmt;
use std::{string::String, vec::Vec};

use grvtcurl_types::{
  AccountId, CurrencyId, Decimal, Environment, EvmAddress, InstrumentHash, NonZeroAddress, Nonce,
  SubAccountId, TimeInForce, TimestampMs, TimestampNs, Utf8Bytes,
  rest::{
    auth::SessionCredentials,
    market::{Currency, Instrument},
    trading::{BuilderFeeSpec, OrderLeg, PRICE_SCALE, Signature},
  },
};
use tidecurl_utils::utf8_from_string;
use vitrina::View;

use crate::{
  error::{DecodeError, SigningError},
  network::{
    COOKIE_HEADER, DEFAULT_SESSION_REFRESH_LEAD_MS, EIP712_DOMAIN_NAME, EIP712_DOMAIN_VERSION,
    GRAVITY_COOKIE_NAME, MAX_WALLET_LOGIN_EXPIRY_NS, SET_COOKIE_HEADER, X_GRVT_ACCOUNT_ID_HEADER,
  },
};

/// Redacted HTTP header pair (`Cookie: gravity=...` + `X-Grvt-Account-Id: ...`) attached to
/// authenticated Trade Data REST requests and Trade WebSocket handshakes.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SessionAuthHeaders {
  cookie_value: Utf8Bytes,
  account_id: AccountId,
}

impl SessionAuthHeaders {
  /// Builds [`SessionAuthHeaders`] from active [`SessionCredentials`].
  pub fn from_credentials(creds: &SessionCredentials) -> Self {
    let raw = creds.gravity_cookie();
    let mut cookie = String::with_capacity(GRAVITY_COOKIE_NAME.len() + 1 + raw.len());
    cookie.push_str(GRAVITY_COOKIE_NAME);
    cookie.push('=');
    cookie.push_str(raw);
    Self {
      cookie_value: utf8_from_string(cookie),
      account_id: creds.account_id().clone(),
    }
  }

  /// Returns the formatted `Cookie` header value (`"gravity=<token>"`).
  #[inline]
  pub fn cookie_header_value(&self) -> &str {
    self.cookie_value.as_str()
  }

  /// Returns the main funding [`AccountId`] for `X-Grvt-Account-Id`.
  #[inline]
  pub const fn account_id(&self) -> &AccountId {
    &self.account_id
  }

  /// Returns the two canonical `(header_name, header_value)` pairs ready for HTTP or WS transport
  /// injection.
  #[inline]
  pub fn as_header_pairs(&self) -> [(&'static str, &str); 2] {
    [
      (COOKIE_HEADER, self.cookie_value.as_str()),
      (X_GRVT_ACCOUNT_ID_HEADER, self.account_id.as_str()),
    ]
  }
}

impl fmt::Debug for SessionAuthHeaders {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("SessionAuthHeaders")
      .field("cookie", &"[REDACTED]")
      .field("account_id", &self.account_id)
      .finish()
  }
}

/// Parses an HTTP-date (`Wed, 21 Oct 2026 07:28:00 GMT` or `Wed, 21-Oct-2026 07:28:00 GMT`) into
/// Unix epoch milliseconds without external date dependencies (`no_std`-compatible).
pub fn parse_http_date_ms(raw: &str) -> Option<TimestampMs> {
  let trimmed = raw.trim();
  let after_day = match trimmed.split_once(',') {
    Some((_, rest)) => rest.trim(),
    None => trimmed,
  };
  let mut parts = after_day.split_ascii_whitespace();
  let first = parts.next()?;
  let (day_str, mon_str, year_str, time_str) = if first.contains('-') {
    // RFC 850 / Go net/http cookie style: `21-Oct-2026 07:28:00 GMT`
    let mut dmy = first.split('-');
    let d = dmy.next()?;
    let m = dmy.next()?;
    let y = dmy.next()?;
    if dmy.next().is_some() {
      return None;
    }
    let t = parts.next()?;
    (d, m, y, t)
  } else {
    // IMF-fixdate style: `21 Oct 2026 07:28:00 GMT`
    let m = parts.next()?;
    let y = parts.next()?;
    let t = parts.next()?;
    (first, m, y, t)
  };
  let tz = parts.next()?;
  if !tz.eq_ignore_ascii_case("GMT") && !tz.eq_ignore_ascii_case("UTC") {
    return None;
  }

  let day: u32 = day_str.parse().ok()?;
  let year: i64 = year_str.parse().ok()?;
  if !(1970..=9999).contains(&year) || !(1..=31).contains(&day) {
    return None;
  }
  let month: u32 = match mon_str {
    "Jan" | "JAN" => 1,
    "Feb" | "FEB" => 2,
    "Mar" | "MAR" => 3,
    "Apr" | "APR" => 4,
    "May" | "MAY" => 5,
    "Jun" | "JUN" => 6,
    "Jul" | "JUL" => 7,
    "Aug" | "AUG" => 8,
    "Sep" | "SEP" => 9,
    "Oct" | "OCT" => 10,
    "Nov" | "NOV" => 11,
    "Dec" | "DEC" => 12,
    _ => return None,
  };

  let mut hms = time_str.split(':');
  let hour: i64 = hms.next()?.parse().ok()?;
  let min: i64 = hms.next()?.parse().ok()?;
  let sec: i64 = hms.next()?.parse().ok()?;
  if hms.next().is_some()
    || !(0..=23).contains(&hour)
    || !(0..=59).contains(&min)
    || !(0..=60).contains(&sec)
  {
    return None;
  }

  // Howard Hinnant's civil-from-days inverse algorithm (proleptic Gregorian -> Unix days).
  let y_adj = if month <= 2 { year - 1 } else { year };
  let era = y_adj.div_euclid(400);
  let yoe = y_adj - era * 400;
  let m_adj = i64::from(month) + if month > 2 { -3 } else { 9 };
  let doy = (153 * m_adj + 2) / 5 + i64::from(day) - 1;
  let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
  let days_since_epoch = era * 146_097 + doe - 719_468;

  let total_secs = days_since_epoch
    .checked_mul(86_400)?
    .checked_add(hour * 3_600 + min * 60 + sec)?;
  total_secs.checked_mul(1_000).map(TimestampMs::new)
}

/// Extracts [`SessionCredentials`] (`gravity` cookie + `X-Grvt-Account-Id` + expiry) from HTTP
/// login response headers returned by `POST /auth/api_key/login` or `POST /auth/wallet/login`.
///
/// Honors `Max-Age` over `Expires` per RFC 6265 §4.1.2.2, falling back to `now + default_ttl_ms`
/// when neither expiry attribute is present.
pub fn parse_session_headers<I, K, V>(
  headers: I,
  now: TimestampMs,
  default_ttl_ms: i64,
) -> Result<SessionCredentials, DecodeError>
where
  I: IntoIterator<Item = (K, V)>,
  K: AsRef<str>,
  V: AsRef<str>,
{
  let mut gravity_token: Option<Utf8Bytes> = None;
  let mut account_id: Option<AccountId> = None;
  let mut max_age_secs: Option<i64> = None;
  let mut expires_ts: Option<TimestampMs> = None;

  for (name, value) in headers {
    let key = name.as_ref();
    let val = value.as_ref().trim();
    if key.eq_ignore_ascii_case(X_GRVT_ACCOUNT_ID_HEADER) && !val.is_empty() {
      account_id = Some(AccountId::from(val));
    } else if key.eq_ignore_ascii_case(SET_COOKIE_HEADER) {
      let mut parts = val.split(';');
      if let Some(first) = parts.next()
        && let Some((ck_name, ck_val)) = first.trim().split_once('=')
        && ck_name.trim() == GRAVITY_COOKIE_NAME
        && !ck_val.trim().is_empty()
      {
        gravity_token = Some(Utf8Bytes::copy_from_str(ck_val.trim()));
        max_age_secs = None;
        expires_ts = None;
        for attr in parts {
          let attr = attr.trim();
          if let Some((ak, av)) = attr.split_once('=') {
            let ak = ak.trim();
            let av = av.trim();
            if ak.eq_ignore_ascii_case("max-age") {
              if let Ok(secs) = av.parse::<i64>() {
                max_age_secs = Some(secs);
              }
            } else if ak.eq_ignore_ascii_case("expires")
              && let Some(ts) = parse_http_date_ms(av)
            {
              expires_ts = Some(ts);
            }
          }
        }
      }
    }
  }

  let cookie = gravity_token.ok_or_else(|| {
    DecodeError::MissingSessionHeader(Utf8Bytes::from_static("Set-Cookie: gravity"))
  })?;
  let account_id = account_id.ok_or_else(|| {
    DecodeError::MissingSessionHeader(Utf8Bytes::from_static("X-Grvt-Account-Id"))
  })?;

  let expires_at = if let Some(secs) = max_age_secs {
    TimestampMs::new(now.as_millis().saturating_add(secs.saturating_mul(1_000)))
  } else if let Some(ts) = expires_ts {
    ts
  } else {
    TimestampMs::new(now.as_millis().saturating_add(default_ttl_ms))
  };

  Ok(SessionCredentials::new(cookie, account_id, expires_at))
}

/// Deterministic, clock-free state tracker for GRVT Edge cookie sessions (`gravity` +
/// `X-Grvt-Account-Id`) with configurable proactive refresh lead time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CookieSessionTracker {
  credentials: Option<SessionCredentials>,
  refresh_lead_ms: i64,
}

impl Default for CookieSessionTracker {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl CookieSessionTracker {
  /// Creates an unauthenticated [`CookieSessionTracker`] with a 60-second proactive refresh lead.
  #[inline]
  pub const fn new() -> Self {
    Self {
      credentials: None,
      refresh_lead_ms: DEFAULT_SESSION_REFRESH_LEAD_MS,
    }
  }

  /// Sets the proactive refresh lead time in milliseconds before cookie expiration.
  #[inline]
  #[must_use]
  pub const fn with_refresh_lead_ms(mut self, lead_ms: i64) -> Self {
    self.refresh_lead_ms = lead_ms;
    self
  }

  /// Returns the configured refresh lead time in milliseconds.
  #[inline]
  pub const fn refresh_lead_ms(&self) -> i64 {
    self.refresh_lead_ms
  }

  /// Returns the stored [`SessionCredentials`], if any.
  #[inline]
  pub const fn credentials(&self) -> Option<&SessionCredentials> {
    self.credentials.as_ref()
  }

  /// Replaces the active session credentials (for example after `/auth/api_key/login`).
  #[inline]
  pub fn update(&mut self, credentials: SessionCredentials) {
    self.credentials = Some(credentials);
  }

  /// Clears stored session credentials (for example on HTTP `401` / error `1000`).
  #[inline]
  pub fn invalidate(&mut self) {
    self.credentials = None;
  }

  /// Returns `true` if a non-expired session is currently stored at `now`.
  #[inline]
  pub const fn is_authenticated(&self, now: TimestampMs) -> bool {
    match &self.credentials {
      Some(creds) => !creds.is_expired(now),
      None => false,
    }
  }

  /// Returns `true` if no session exists or the active session is within `refresh_lead_ms` of
  /// expiration at `now`.
  #[inline]
  pub const fn needs_refresh(&self, now: TimestampMs) -> bool {
    match &self.credentials {
      Some(creds) => creds.needs_refresh(now, self.refresh_lead_ms),
      None => true,
    }
  }

  /// Returns ready-to-attach [`SessionAuthHeaders`] if the stored session is still valid at `now`.
  pub fn auth_headers(&self, now: TimestampMs) -> Option<SessionAuthHeaders> {
    let creds = self.credentials.as_ref()?;
    if creds.is_expired(now) {
      return None;
    }
    Some(SessionAuthHeaders::from_credentials(creds))
  }
}

/// EIP-712 signing domain metadata for GRVT Exchange (`name: "GRVT Exchange"`, `version: "0"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct Eip712Domain {
  /// EIP-712 domain name (`"GRVT Exchange"`).
  #[view(get(const = false))]
  name: Utf8Bytes,
  /// EIP-712 domain version (`"0"`).
  #[view(get(const = false))]
  version: Utf8Bytes,
  /// Target GRVT EIP-712 chain ID (`325` Mainnet, `326` Testnet, `327` Staging/Dev).
  chain_id: u64,
}

impl Eip712Domain {
  /// Returns the canonical GRVT EIP-712 signing domain for `environment`.
  #[inline]
  pub const fn grvt(environment: Environment) -> Self {
    Self {
      name: Utf8Bytes::from_static(EIP712_DOMAIN_NAME),
      version: Utf8Bytes::from_static(EIP712_DOMAIN_VERSION),
      chain_id: environment.chain_id(),
    }
  }
}

/// Fixed-point scaled EIP-712 `OrderLeg` ready for external cryptographic signing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct Eip712OrderLeg {
  /// `0x`-prefixed `uint256` instrument hash (`OrderLeg.assetID`).
  asset_id: InstrumentHash,
  /// Base quantity scaled by `floor(size * 10^base_decimals)` (`uint64 contractSize`).
  contract_size: u64,
  /// Limit price scaled by `floor(limit_price * 10^9)` (`uint64 limitPrice`, `0` for market).
  limit_price: u64,
  /// `true` when buying the base contract (`bool isBuyingContract`).
  is_buying_contract: bool,
}

impl Eip712OrderLeg {
  /// Scales a wire [`OrderLeg`] using its corresponding [`Instrument`] specification
  /// (`instrument_hash` and `base_decimals`) without floating-point arithmetic.
  pub fn try_from_order_leg(leg: &OrderLeg, instrument: &Instrument) -> Result<Self, SigningError> {
    if leg.instrument() != instrument.instrument() {
      return Err(SigningError::ScalingOverflow(Utf8Bytes::from_static(
        "order leg instrument does not match instrument metadata",
      )));
    }
    let asset_id = InstrumentHash::try_new(instrument.instrument_hash().as_str())?;
    let contract_size = leg
      .size()
      .floor_scaled_u64(instrument.base_decimals())
      .ok_or_else(|| SigningError::ScalingOverflow(Utf8Bytes::from_static("contractSize")))?;
    let limit_price = leg
      .limit_price()
      .floor_scaled_u64(PRICE_SCALE)
      .ok_or_else(|| SigningError::ScalingOverflow(Utf8Bytes::from_static("limitPrice")))?;
    Ok(Self {
      asset_id,
      contract_size,
      limit_price,
      is_buying_contract: leg.is_buying_asset(),
    })
  }
}

/// Canonical EIP-712 `Order` or `OrderWithBuilderFee` payload ready for external secp256k1
/// signing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct OrderSignPayload {
  /// Target GRVT EIP-712 domain.
  domain: Eip712Domain,
  /// Trading sub-account identifier (`uint64 subAccountID`).
  sub_account_id: SubAccountId,
  /// `true` for a market order (`bool isMarket`).
  is_market: bool,
  /// Order time-in-force policy (`uint8 timeInForce = time_in_force.eip712_code()`).
  time_in_force: TimeInForce,
  /// Maker-only flag (`bool postOnly`).
  post_only: bool,
  /// Position-reducing flag (`bool reduceOnly`).
  reduce_only: bool,
  /// Fixed-point scaled order legs (`OrderLeg[] legs`).
  #[view(get(const = false))]
  legs: Vec<Eip712OrderLeg>,
  /// Optional non-zero builder EVM address (`OrderWithBuilderFee.builder`).
  builder: Option<NonZeroAddress>,
  /// Optional builder fee scaled to centibeeps (`floor(fee * 10^4)`, `uint32 builderFee`).
  builder_fee_centibeeps: Option<u32>,
  /// Single-use EIP-712 nonce (`uint32 nonce`).
  nonce: Nonce,
  /// Order signature expiration in Unix nanoseconds (`int64 expiration`).
  expiration: TimestampNs,
}

impl OrderSignPayload {
  /// Constructs a validated [`OrderSignPayload`] for either plain `Order` (`builder_fee: None`) or
  /// `OrderWithBuilderFee` (`builder_fee: Some`).
  #[allow(
    clippy::too_many_arguments,
    reason = "GRVT EIP-712 Order / OrderWithBuilderFee struct defines 10 signed fields"
  )]
  pub fn try_new(
    environment: Environment,
    sub_account_id: SubAccountId,
    is_market: bool,
    time_in_force: TimeInForce,
    post_only: bool,
    reduce_only: bool,
    legs: Vec<Eip712OrderLeg>,
    builder_fee: Option<&BuilderFeeSpec>,
    nonce: Nonce,
    expiration: TimestampNs,
  ) -> Result<Self, SigningError> {
    if legs.is_empty() {
      return Err(SigningError::ScalingOverflow(Utf8Bytes::from_static(
        "order requires at least one leg",
      )));
    }
    let (builder, builder_fee_centibeeps) = match builder_fee {
      Some(spec) => {
        let cb = spec
          .fee_centibeeps()
          .ok_or_else(|| SigningError::ScalingOverflow(Utf8Bytes::from_static("builderFee")))?;
        (Some(spec.builder().clone()), Some(cb))
      }
      None => (None, None),
    };
    Ok(Self {
      domain: Eip712Domain::grvt(environment),
      sub_account_id,
      is_market,
      time_in_force,
      post_only,
      reduce_only,
      legs,
      builder,
      builder_fee_centibeeps,
      nonce,
      expiration,
    })
  }

  /// Returns the EIP-712 primary type name: `"OrderWithBuilderFee"` when a builder fee is attached,
  /// or `"Order"` otherwise.
  #[inline]
  pub const fn primary_type(&self) -> &'static str {
    if self.builder.is_some() {
      "OrderWithBuilderFee"
    } else {
      "Order"
    }
  }

  /// Returns the numeric EIP-712 `uint8 timeInForce` code (`1..=5`).
  #[inline]
  pub const fn time_in_force_code(&self) -> u8 {
    self.time_in_force.eip712_code()
  }
}

/// Canonical EIP-712 `Transfer` / `Withdrawal` payload ready for external signing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct TransferSignPayload {
  /// Target GRVT EIP-712 domain.
  domain: Eip712Domain,
  /// Sender main funding account EVM address (`address fromAccount`).
  from_account: EvmAddress,
  /// Source sub-account ID (`0` for main funding account, `uint64 fromSubAccount`).
  from_sub_account: SubAccountId,
  /// Recipient main funding account or L1 withdrawal address (`address toAccount`).
  to_account: EvmAddress,
  /// Destination sub-account ID (`0` for main funding account or withdrawals).
  to_sub_account: SubAccountId,
  /// Numeric GRVT currency ID (`tokenCurrency`, e.g. `3` for `USDT`, `256` for `GHYLD`).
  token_currency: CurrencyId,
  /// Token amount scaled by `floor(amount * 10^balance_decimals)` (`uint64 numTokens`).
  num_tokens: u64,
  /// Single-use EIP-712 nonce (`uint32 nonce`).
  nonce: Nonce,
  /// Signature expiration in Unix nanoseconds (`int64 expiration`).
  expiration: TimestampNs,
}

impl TransferSignPayload {
  /// Validates addresses and scales `amount` using `currency.balance_decimals()`.
  #[allow(
    clippy::too_many_arguments,
    reason = "GRVT EIP-712 Transfer struct defines 8 signed fields"
  )]
  pub fn try_new(
    environment: Environment,
    from_account: impl AsRef<str>,
    from_sub_account: SubAccountId,
    to_account: impl AsRef<str>,
    to_sub_account: SubAccountId,
    currency: &Currency,
    amount: Decimal,
    nonce: Nonce,
    expiration: TimestampNs,
  ) -> Result<Self, SigningError> {
    let from_account = EvmAddress::try_new(from_account)?;
    let to_account = EvmAddress::try_new(to_account)?;
    let num_tokens = amount
      .floor_scaled_u64(i32::from(currency.balance_decimals()))
      .ok_or_else(|| SigningError::ScalingOverflow(Utf8Bytes::from_static("numTokens")))?;
    Ok(Self {
      domain: Eip712Domain::grvt(environment),
      from_account,
      from_sub_account,
      to_account,
      to_sub_account,
      token_currency: currency.id(),
      num_tokens,
      nonce,
      expiration,
    })
  }
}

/// Canonical EIP-712 `WalletLogin(address signer, uint32 nonce, int64 expiration)` payload ready
/// for external signing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct WalletLoginSignPayload {
  /// Target GRVT EIP-712 domain.
  domain: Eip712Domain,
  /// Wallet address being authenticated (`address signer`).
  signer: EvmAddress,
  /// Single-use EIP-712 nonce (`uint32 nonce`).
  nonce: Nonce,
  /// Signature expiration in Unix nanoseconds (`int64 expiration`, max 5 minutes ahead).
  expiration: TimestampNs,
}

impl WalletLoginSignPayload {
  /// Validates `signer` and enforces GRVT's 5-minute maximum `WalletLogin` expiration window
  /// relative to `now`.
  pub fn try_new(
    environment: Environment,
    signer: impl AsRef<str>,
    nonce: Nonce,
    now: TimestampNs,
    expiration: TimestampNs,
  ) -> Result<Self, SigningError> {
    let signer = EvmAddress::try_new(signer)?;
    let delta = expiration.as_nanos().checked_sub(now.as_nanos());
    match delta {
      Some(d) if d > 0 && d <= MAX_WALLET_LOGIN_EXPIRY_NS => Ok(Self {
        domain: Eip712Domain::grvt(environment),
        signer,
        nonce,
        expiration,
      }),
      _ => Err(SigningError::ExpirationWindowExceeded),
    }
  }
}

/// Pure zero-crypto trait implemented by callers' EIP-712 secp256k1 GRVT signer backend.
pub trait GrvtSigner {
  /// Signs an `Order` or `OrderWithBuilderFee` EIP-712 payload.
  fn sign_order(&self, payload: &OrderSignPayload) -> Result<Signature, SigningError>;

  /// Signs a `Transfer` or `Withdrawal` EIP-712 payload.
  fn sign_transfer(&self, payload: &TransferSignPayload) -> Result<Signature, SigningError>;

  /// Signs a `WalletLogin` EIP-712 payload for `POST /auth/wallet/login`.
  fn sign_wallet_login(&self, payload: &WalletLoginSignPayload) -> Result<Signature, SigningError>;
}
