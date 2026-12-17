//! Validated GRVT multi-host REST and WebSocket endpoint configuration built on
//! `tidecurl_utils::ValidatedEndpoint`.

use std::string::String;

use grvtcurl_types::{Environment, Utf8Bytes};
use tidecurl_utils::ValidatedEndpoint;
use vitrina::View;

use crate::{
  error::{EndpointConfigError, EndpointUrlField},
  network::EndpointHost,
};

fn validate_rest(
  field: EndpointUrlField,
  raw: &str,
) -> Result<ValidatedEndpoint, EndpointConfigError> {
  ValidatedEndpoint::parse_http_base(raw).map_err(|reason| EndpointConfigError::new(field, reason))
}

fn validate_ws(
  field: EndpointUrlField,
  raw: &str,
) -> Result<ValidatedEndpoint, EndpointConfigError> {
  ValidatedEndpoint::parse_ws(raw).map_err(|reason| EndpointConfigError::new(field, reason))
}

/// Optional per-host URL overrides used to construct [`Endpoints`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(attrs(inline)))]
pub struct EndpointOptions {
  /// Target GRVT deployment environment supplying canonical defaults.
  #[view(get(const), with(attrs(inline)))]
  environment: Environment,
  /// Optional override for the Edge authentication REST base URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  edge_rest_url: Option<String>,
  /// Optional override for the public Market Data REST base URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  market_data_rest_url: Option<String>,
  /// Optional override for the authenticated Trade Data REST base URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  trades_rest_url: Option<String>,
  /// Optional override for the public Market Data `/ws/full` WebSocket URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  market_data_ws_url: Option<String>,
  /// Optional override for the authenticated Trade Data `/ws/full` WebSocket URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  trades_ws_url: Option<String>,
  /// Optional override for the compact public Market Data `/ws/lite` WebSocket URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  market_data_lite_ws_url: Option<String>,
  /// Optional override for the compact authenticated Trade Data `/ws/lite` WebSocket URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  trades_lite_ws_url: Option<String>,
}

impl Default for EndpointOptions {
  #[inline]
  fn default() -> Self {
    Self::official(Environment::Mainnet)
  }
}

impl EndpointOptions {
  /// Creates options targeting canonical GRVT URLs for `environment`.
  #[inline]
  pub const fn official(environment: Environment) -> Self {
    Self {
      environment,
      edge_rest_url: None,
      market_data_rest_url: None,
      trades_rest_url: None,
      market_data_ws_url: None,
      trades_ws_url: None,
      market_data_lite_ws_url: None,
      trades_lite_ws_url: None,
    }
  }

  /// Validates all overrides and constructs resolved [`Endpoints`].
  #[inline]
  pub fn resolve(&self) -> Result<Endpoints, EndpointConfigError> {
    Endpoints::from_options(self)
  }
}

/// Validated multi-host base URLs for GRVT Edge, Market Data, and Trade Data REST/WS services.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Endpoints {
  environment: Environment,
  edge_rest: ValidatedEndpoint,
  market_data_rest: ValidatedEndpoint,
  trades_rest: ValidatedEndpoint,
  market_data_ws: ValidatedEndpoint,
  trades_ws: ValidatedEndpoint,
  market_data_lite_ws: ValidatedEndpoint,
  trades_lite_ws: ValidatedEndpoint,
}

impl Endpoints {
  /// Returns canonical GRVT Mainnet endpoints.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_environment(Environment::Mainnet)
  }

  /// Returns canonical GRVT Testnet endpoints.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_environment(Environment::Testnet)
  }

  /// Returns canonical GRVT endpoints for `environment`.
  pub fn for_environment(environment: Environment) -> Self {
    Self {
      environment,
      edge_rest: ValidatedEndpoint::parse_http_base(
        EndpointHost::EdgeRest.default_url(environment),
      )
      .expect("canonical edge REST URL is valid"),
      market_data_rest: ValidatedEndpoint::parse_http_base(
        EndpointHost::MarketDataRest.default_url(environment),
      )
      .expect("canonical market-data REST URL is valid"),
      trades_rest: ValidatedEndpoint::parse_http_base(
        EndpointHost::TradesRest.default_url(environment),
      )
      .expect("canonical trades REST URL is valid"),
      market_data_ws: ValidatedEndpoint::parse_ws(
        EndpointHost::MarketDataWs.default_url(environment),
      )
      .expect("canonical market-data WS URL is valid"),
      trades_ws: ValidatedEndpoint::parse_ws(EndpointHost::TradesWs.default_url(environment))
        .expect("canonical trades WS URL is valid"),
      market_data_lite_ws: ValidatedEndpoint::parse_ws(
        EndpointHost::MarketDataLiteWs.default_url(environment),
      )
      .expect("canonical market-data lite WS URL is valid"),
      trades_lite_ws: ValidatedEndpoint::parse_ws(
        EndpointHost::TradesLiteWs.default_url(environment),
      )
      .expect("canonical trades lite WS URL is valid"),
    }
  }

  /// Validates and constructs [`Endpoints`] from [`EndpointOptions`].
  pub fn from_options(options: &EndpointOptions) -> Result<Self, EndpointConfigError> {
    let env = options.environment();
    let edge_rest = match options.edge_rest_url() {
      Some(url) => validate_rest(EndpointUrlField::EdgeRest, url)?,
      None => validate_rest(
        EndpointUrlField::EdgeRest,
        EndpointHost::EdgeRest.default_url(env),
      )?,
    };
    let market_data_rest = match options.market_data_rest_url() {
      Some(url) => validate_rest(EndpointUrlField::MarketDataRest, url)?,
      None => validate_rest(
        EndpointUrlField::MarketDataRest,
        EndpointHost::MarketDataRest.default_url(env),
      )?,
    };
    let trades_rest = match options.trades_rest_url() {
      Some(url) => validate_rest(EndpointUrlField::TradesRest, url)?,
      None => validate_rest(
        EndpointUrlField::TradesRest,
        EndpointHost::TradesRest.default_url(env),
      )?,
    };
    let market_data_ws = match options.market_data_ws_url() {
      Some(url) => validate_ws(EndpointUrlField::MarketDataWs, url)?,
      None => validate_ws(
        EndpointUrlField::MarketDataWs,
        EndpointHost::MarketDataWs.default_url(env),
      )?,
    };
    let trades_ws = match options.trades_ws_url() {
      Some(url) => validate_ws(EndpointUrlField::TradesWs, url)?,
      None => validate_ws(
        EndpointUrlField::TradesWs,
        EndpointHost::TradesWs.default_url(env),
      )?,
    };
    let market_data_lite_ws = match options.market_data_lite_ws_url() {
      Some(url) => validate_ws(EndpointUrlField::MarketDataLiteWs, url)?,
      None => validate_ws(
        EndpointUrlField::MarketDataLiteWs,
        EndpointHost::MarketDataLiteWs.default_url(env),
      )?,
    };
    let trades_lite_ws = match options.trades_lite_ws_url() {
      Some(url) => validate_ws(EndpointUrlField::TradesLiteWs, url)?,
      None => validate_ws(
        EndpointUrlField::TradesLiteWs,
        EndpointHost::TradesLiteWs.default_url(env),
      )?,
    };
    Ok(Self {
      environment: env,
      edge_rest,
      market_data_rest,
      trades_rest,
      market_data_ws,
      trades_ws,
      market_data_lite_ws,
      trades_lite_ws,
    })
  }

  /// Returns the target GRVT [`Environment`].
  #[inline]
  pub const fn environment(&self) -> Environment {
    self.environment
  }

  /// Returns the validated endpoint for `host`.
  #[inline]
  pub const fn endpoint_for(&self, host: EndpointHost) -> &ValidatedEndpoint {
    match host {
      EndpointHost::EdgeRest => &self.edge_rest,
      EndpointHost::MarketDataRest => &self.market_data_rest,
      EndpointHost::TradesRest => &self.trades_rest,
      EndpointHost::MarketDataWs => &self.market_data_ws,
      EndpointHost::TradesWs => &self.trades_ws,
      EndpointHost::MarketDataLiteWs => &self.market_data_lite_ws,
      EndpointHost::TradesLiteWs => &self.trades_lite_ws,
    }
  }

  /// Returns the normalized base URL string for `host`.
  #[inline]
  pub fn base_url_for(&self, host: EndpointHost) -> &str {
    self.endpoint_for(host).as_str()
  }

  /// Joins the validated base URL for `host` with a relative `path_and_query`.
  #[inline]
  pub fn resolve_url(&self, host: EndpointHost, path_and_query: &str) -> Utf8Bytes {
    self.endpoint_for(host).join_path_and_query(path_and_query)
  }
}

impl Default for Endpoints {
  #[inline]
  fn default() -> Self {
    Self::mainnet()
  }
}
