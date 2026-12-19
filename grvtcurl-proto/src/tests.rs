use core::time::Duration;

use crate::{
  AuthRequirement, ClockOffsetTracker, EndpointConfigError, EndpointHost, EndpointUrlField,
  Environment, GrvtResponseHeaders, HttpMethod, VERSION,
};

#[test]
fn core_network_headers_and_clock() {
  assert!(!VERSION.is_empty());
  assert_eq!(Environment::Mainnet.chain_id(), 325);
  assert_eq!(Environment::Testnet.chain_id(), 326);
  assert_eq!(Environment::Staging.chain_id(), 327);
  assert_eq!(
    EndpointHost::EdgeRest.default_url(Environment::Mainnet),
    "https://edge.grvt.io"
  );
  assert_eq!(
    EndpointHost::MarketDataRest.default_url(Environment::Mainnet),
    "https://market-data.grvt.io"
  );
  assert_eq!(
    EndpointHost::TradesRest.default_url(Environment::Mainnet),
    "https://trades.grvt.io"
  );
  assert_eq!(
    EndpointHost::MarketDataWs.default_url(Environment::Testnet),
    "wss://market-data.testnet.grvt.io/ws/full"
  );
  assert_eq!(
    EndpointHost::TradesLiteWs.default_url(Environment::Mainnet),
    "wss://trades.grvt.io/ws/lite"
  );
  assert_eq!(
    AuthRequirement::CookieSessionAndEip712.as_str(),
    "cookie-session-and-eip712"
  );
  assert_eq!(HttpMethod::Post.as_str(), "POST");

  let headers = GrvtResponseHeaders::parse([
    ("Retry-After", "8"),
    ("X-RateLimit-Remaining", "42"),
    ("X-RateLimit-Reset", "30"),
  ]);
  assert_eq!(headers.retry_after(), Some(Duration::from_secs(8)));
  assert_eq!(headers.ratelimit_remaining(), Some(42));
  assert_eq!(headers.ratelimit_reset_secs(), Some(30));

  let mut clock = ClockOffsetTracker::new();
  assert_eq!(clock.adjust_from_server_time_ms(1_000, 1_100), 100);
  assert_eq!(clock.offset_ms(), 100);
  assert_eq!(clock.adjusted_timestamp_ms(2_000), 2_100);

  let err = EndpointConfigError::new(
    EndpointUrlField::EdgeRest,
    tidecurl_utils::EndpointUrlError::Empty,
  );
  assert_eq!(err.field(), EndpointUrlField::EdgeRest);
  assert!(std::format!("{err}").contains("edge_rest_url"));

  for (host, expected) in [
    (EndpointHost::EdgeRest, "edge-rest"),
    (EndpointHost::MarketDataRest, "market-data-rest"),
    (EndpointHost::TradesRest, "trades-rest"),
    (EndpointHost::MarketDataWs, "market-data-ws"),
    (EndpointHost::TradesWs, "trades-ws"),
    (EndpointHost::MarketDataLiteWs, "market-data-lite-ws"),
    (EndpointHost::TradesLiteWs, "trades-lite-ws"),
  ] {
    assert_eq!(std::format!("{host}"), expected);
    for env in [
      Environment::Mainnet,
      Environment::Testnet,
      Environment::Staging,
      Environment::Dev,
    ] {
      assert!(!host.default_url(env).is_empty());
    }
  }

  for (field, expected) in [
    (EndpointUrlField::EdgeRest, "edge_rest_url"),
    (EndpointUrlField::MarketDataRest, "market_data_rest_url"),
    (EndpointUrlField::TradesRest, "trades_rest_url"),
    (EndpointUrlField::MarketDataWs, "market_data_ws_url"),
    (EndpointUrlField::TradesWs, "trades_ws_url"),
    (
      EndpointUrlField::MarketDataLiteWs,
      "market_data_lite_ws_url",
    ),
    (EndpointUrlField::TradesLiteWs, "trades_lite_ws_url"),
  ] {
    assert_eq!(std::format!("{field}"), expected);
  }

  // Unrecognized header name and invalid numeric rate-limit headers are ignored cleanly.
  let ignored = GrvtResponseHeaders::parse([
    ("Content-Type", "application/json"),
    ("X-RateLimit-Remaining", "not-a-num"),
    ("X-RateLimit-Reset", "not-a-num"),
  ]);
  assert_eq!(ignored, GrvtResponseHeaders::default());
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use core::{str::FromStr, time::Duration};
  use std::{format, vec};

  use grvtcurl_types::{
    ApiError, CurrencyId, CurrencySymbol, Decimal, Environment, ErrorCode, InstrumentHash,
    InstrumentName, NonZeroAddress, Nonce, SubAccountId, TimeInForce, TimestampMs, TimestampNs,
    rest::{market::Currency, trading::BuilderFeeSpec},
  };

  use crate::{
    ApiErrorResponse, CookieSessionTracker, Eip712Domain, Eip712OrderLeg, EndpointHost,
    EndpointOptions, EndpointUrlField, Endpoints, GrvtResponseHeaders, L2BookState,
    OrderSignPayload, RateLimitBudget, SigningError, TransferSignPayload, WalletLoginSignPayload,
    network::{DEFAULT_SESSION_REFRESH_LEAD_MS, DEFAULT_SESSION_TTL_MS},
    parse_http_date_ms, parse_session_headers,
  };

  #[test]
  fn endpoints_validation_and_resolution() {
    let ep = Endpoints::mainnet();
    assert_eq!(ep.environment(), Environment::Mainnet);
    assert_eq!(
      ep.resolve_url(EndpointHost::MarketDataRest, "/full/v1/ticker")
        .as_str(),
      "https://market-data.grvt.io/full/v1/ticker"
    );
    assert_eq!(
      ep.base_url_for(EndpointHost::TradesWs),
      "wss://trades.grvt.io/ws/full"
    );

    let custom = EndpointOptions::official(Environment::Testnet)
      .with_edge_rest_url("https://proxy.example.com/edge/")
      .with_trades_ws_url("wss://proxy.example.com/trades/ws/full")
      .resolve()
      .unwrap();
    assert_eq!(
      custom.base_url_for(EndpointHost::EdgeRest),
      "https://proxy.example.com/edge"
    );
    assert_eq!(
      custom.base_url_for(EndpointHost::TradesWs),
      "wss://proxy.example.com/trades/ws/full"
    );

    let bad = EndpointOptions::official(Environment::Mainnet)
      .with_trades_rest_url("ftp://bad.example.com")
      .resolve()
      .unwrap_err();
    assert_eq!(bad.field(), EndpointUrlField::TradesRest);

    let bad_ws = EndpointOptions::official(Environment::Mainnet)
      .with_market_data_ws_url("https://not-ws.example.com/ws/full")
      .resolve()
      .unwrap_err();
    assert_eq!(bad_ws.field(), EndpointUrlField::MarketDataWs);
  }

  #[test]
  fn rate_limit_budget_sync() {
    let mut budget = RateLimitBudget::grvt_default();
    assert_eq!(budget.config().max_weight(), 1_500);
    assert_eq!(budget.try_acquire(1_000, 100), Ok(()));
    assert_eq!(budget.remaining(1_000), 1_400);

    let headers =
      GrvtResponseHeaders::parse([("x-ratelimit-remaining", "25"), ("retry-after", "3")]);
    budget.sync_from_headers(1_000, &headers);
    assert_eq!(budget.retry_after(2_000, 1), Some(Duration::from_secs(2)));
    assert!(budget.can_acquire(4_000, 10));
  }

  #[test]
  fn cookie_session_parsing_redaction_and_tracker() {
    // Epoch sanity: Thu, 01 Jan 1970 00:00:00 GMT == 0 ms.
    assert_eq!(
      parse_http_date_ms("Thu, 01 Jan 1970 00:00:00 GMT"),
      Some(TimestampMs::new(0))
    );
    // 2026-10-21T07:28:00Z == 1_792_567_680_000 ms (RFC 9110 and RFC 850 forms).
    let expected = TimestampMs::new(1_792_567_680_000);
    assert_eq!(
      parse_http_date_ms("Wed, 21 Oct 2026 07:28:00 GMT"),
      Some(expected)
    );
    assert_eq!(
      parse_http_date_ms("Wed, 21-Oct-2026 07:28:00 GMT"),
      Some(expected)
    );
    assert_eq!(parse_http_date_ms("not a date"), None);

    let now = TimestampMs::new(1_792_560_000_000);
    let creds = parse_session_headers(
      [
        ("Set-Cookie", "other=ignore; Path=/"),
        (
          "Set-Cookie",
          "gravity=secret_jwt_token_xyz; Path=/; HttpOnly; Secure; Expires=Wed, 21 Oct 2026 07:28:00 GMT",
        ),
        ("X-Grvt-Account-Id", "acc_main_001"),
      ],
      now,
      DEFAULT_SESSION_TTL_MS,
    )
    .unwrap();
    assert_eq!(creds.gravity_cookie(), "secret_jwt_token_xyz");
    assert_eq!(creds.account_id().as_str(), "acc_main_001");
    assert_eq!(creds.expires_at(), expected);

    // Max-Age overrides Expires per RFC 6265.
    let creds_max_age = parse_session_headers(
      [
        (
          "set-cookie",
          "gravity=tok2; Max-Age=120; Expires=Wed, 21 Oct 2026 07:28:00 GMT",
        ),
        ("x-grvt-account-id", "acc_main_001"),
      ],
      now,
      DEFAULT_SESSION_TTL_MS,
    )
    .unwrap();
    assert_eq!(
      creds_max_age.expires_at(),
      TimestampMs::new(now.as_millis() + 120_000)
    );

    // Missing gravity cookie or account ID returns MissingSessionHeader.
    assert!(
      parse_session_headers(
        [("X-Grvt-Account-Id", "acc_1")],
        now,
        DEFAULT_SESSION_TTL_MS
      )
      .is_err()
    );
    assert!(
      parse_session_headers(
        [("Set-Cookie", "gravity=abc; Path=/")],
        now,
        DEFAULT_SESSION_TTL_MS
      )
      .is_err()
    );

    let mut tracker = CookieSessionTracker::new().with_refresh_lead_ms(30_000);
    assert!(!tracker.is_authenticated(now));
    assert!(tracker.needs_refresh(now));
    tracker.update(creds_max_age);
    assert!(tracker.is_authenticated(now));
    assert!(!tracker.needs_refresh(now));
    assert!(tracker.needs_refresh(TimestampMs::new(now.as_millis() + 95_000)));
    assert!(!tracker.is_authenticated(TimestampMs::new(now.as_millis() + 120_000)));

    let auth_headers = tracker.auth_headers(now).unwrap();
    assert_eq!(auth_headers.cookie_header_value(), "gravity=tok2");
    assert_eq!(
      auth_headers.as_header_pairs(),
      [
        ("cookie", "gravity=tok2"),
        ("x-grvt-account-id", "acc_main_001")
      ]
    );
    assert!(!format!("{auth_headers:?}").contains("tok2"));

    tracker.invalidate();
    assert!(!tracker.is_authenticated(now));
  }

  #[test]
  fn eip712_signing_payloads_and_scaling() {
    let domain = Eip712Domain::grvt(Environment::Mainnet);
    assert_eq!(domain.name(), "GRVT Exchange");
    assert_eq!(domain.version(), "0");
    assert_eq!(domain.chain_id(), 325);

    let leg = Eip712OrderLeg::new(
      InstrumentHash::try_new("0x030501").unwrap(),
      500_000_000,
      95_000_000_000_000,
      true,
    );

    // Plain Order vs OrderWithBuilderFee.
    let plain = OrderSignPayload::try_new(
      Environment::Mainnet,
      SubAccountId::new(12345),
      false,
      TimeInForce::GoodTillTime,
      true,
      false,
      vec![leg.clone()],
      None,
      Nonce::new(7),
      TimestampNs::new(1_800_000_000_000_000_000),
    )
    .unwrap();
    assert_eq!(plain.primary_type(), "Order");
    assert_eq!(plain.time_in_force_code(), 1);
    assert_eq!(plain.builder(), None);
    assert_eq!(plain.builder_fee_centibeeps(), None);

    let builder_spec = BuilderFeeSpec::try_new(
      NonZeroAddress::try_new("0x1111111111111111111111111111111111111111").unwrap(),
      Decimal::from_str("0.001").unwrap(),
    )
    .unwrap();
    let with_builder = OrderSignPayload::try_new(
      Environment::Testnet,
      SubAccountId::new(12345),
      false,
      TimeInForce::ImmediateOrCancel,
      false,
      false,
      vec![leg],
      Some(&builder_spec),
      Nonce::new(8),
      TimestampNs::new(1_800_000_000_000_000_000),
    )
    .unwrap();
    assert_eq!(with_builder.primary_type(), "OrderWithBuilderFee");
    assert_eq!(with_builder.domain().chain_id(), 326);
    assert_eq!(with_builder.builder_fee_centibeeps(), Some(10));

    // Empty legs rejected.
    assert!(
      OrderSignPayload::try_new(
        Environment::Mainnet,
        SubAccountId::new(1),
        false,
        TimeInForce::GoodTillTime,
        false,
        false,
        vec![],
        None,
        Nonce::new(1),
        TimestampNs::new(100),
      )
      .is_err()
    );

    // Transfer fixed-point scaling (USDT: id = 3, 6 decimals).
    let usdt = Currency::new(CurrencyId::USDT, CurrencySymbol::from("USDT"), 6, 1_000_000);
    let xfer = TransferSignPayload::try_new(
      Environment::Mainnet,
      "0x1111111111111111111111111111111111111111",
      SubAccountId::MAIN,
      "0x2222222222222222222222222222222222222222",
      SubAccountId::new(999),
      &usdt,
      Decimal::from_str("12.3456789").unwrap(),
      Nonce::new(42),
      TimestampNs::new(1_800_000_000_000_000_000),
    )
    .unwrap();
    assert_eq!(xfer.token_currency(), CurrencyId::USDT);
    assert_eq!(xfer.num_tokens(), 12_345_678);

    // WalletLogin enforces 5-minute max horizon.
    let now_ns = TimestampNs::new(1_700_000_000_000_000_000);
    assert!(
      WalletLoginSignPayload::try_new(
        Environment::Mainnet,
        "0x1111111111111111111111111111111111111111",
        Nonce::new(1),
        now_ns,
        TimestampNs::new(now_ns.as_nanos() + 60_000_000_000),
      )
      .is_ok()
    );
    assert!(matches!(
      WalletLoginSignPayload::try_new(
        Environment::Mainnet,
        "0x1111111111111111111111111111111111111111",
        Nonce::new(1),
        now_ns,
        TimestampNs::new(now_ns.as_nanos() + 301_000_000_000),
      ),
      Err(SigningError::ExpirationWindowExceeded)
    ));

    let book = L2BookState::new(InstrumentName::from("BTC_USDT_Perp"));
    assert!(!book.is_synced());
    assert_eq!(book.best_bid(), None);
  }

  #[test]
  fn alloc_endpoints_rate_limit_dates_sessions_and_error_coverage() {
    // Endpoints default, testnet, and all custom URL override branches.
    assert_eq!(
      EndpointOptions::default().resolve().unwrap(),
      Endpoints::default()
    );
    let testnet = Endpoints::testnet();
    assert_eq!(testnet.environment(), Environment::Testnet);
    let overridden = EndpointOptions::official(Environment::Staging)
      .with_market_data_rest_url("https://md.example.com")
      .with_market_data_lite_ws_url("wss://md.example.com/ws/lite")
      .with_trades_lite_ws_url("wss://tr.example.com/ws/lite")
      .resolve()
      .unwrap();
    assert_eq!(
      overridden.base_url_for(EndpointHost::MarketDataRest),
      "https://md.example.com"
    );
    assert_eq!(
      overridden.base_url_for(EndpointHost::MarketDataLiteWs),
      "wss://md.example.com/ws/lite"
    );
    assert_eq!(
      overridden.base_url_for(EndpointHost::TradesLiteWs),
      "wss://tr.example.com/ws/lite"
    );

    // RateLimitBudget default, used(), and partial header sync branches.
    let mut budget = RateLimitBudget::default();
    assert_eq!(budget.used(1_000), 0);
    assert_eq!(budget.try_acquire(1_000, 100), Ok(()));
    assert_eq!(budget.used(1_000), 100);
    let only_retry = GrvtResponseHeaders::parse([("retry-after", "2")]);
    budget.sync_from_headers(1_000, &only_retry);
    assert_eq!(
      budget.retry_after(1_500, 1),
      Some(Duration::from_millis(1_500))
    );
    let only_remaining =
      GrvtResponseHeaders::parse([("x-ratelimit-remaining", "50"), ("x-ratelimit-reset", "10")]);
    budget.sync_from_headers(4_000, &only_remaining);
    assert!(budget.remaining(4_000) <= 50);

    // parse_http_date_ms all 12 months, UTC, no weekday, and every rejection branch.
    for month in [
      "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ] {
      let s = format!("01 {month} 2026 00:00:00 UTC");
      assert!(parse_http_date_ms(&s).is_some(), "month {month}");
    }
    assert_eq!(
      parse_http_date_ms("Wed, 21-Oct-2026-extra 07:28:00 GMT"),
      None
    );
    assert_eq!(parse_http_date_ms("Wed, 21 Oct 2026 07:28:00 PST"), None);
    assert_eq!(parse_http_date_ms("Thu, 01 Jan 1969 00:00:00 GMT"), None);
    assert_eq!(parse_http_date_ms("Thu, 32 Jan 2026 00:00:00 GMT"), None);
    assert_eq!(parse_http_date_ms("Thu, 01 Foo 2026 00:00:00 GMT"), None);
    assert_eq!(parse_http_date_ms("Thu, 01 Jan 2026 25:00:00 GMT"), None);
    assert_eq!(parse_http_date_ms("Thu, 01 Jan 2026 00:00:00:00 GMT"), None);

    // parse_session_headers fallback TTL, invalid Max-Age/Expires, unrelated & empty headers.
    let now = TimestampMs::new(1_000_000);
    let fallback_creds = parse_session_headers(
      [
        ("Content-Type", "application/json"),
        ("Set-Cookie", "gravity=; Path=/"),
        (
          "Set-Cookie",
          "gravity=tok_fallback; Max-Age=bad; Expires=not-a-date; HttpOnly",
        ),
        ("X-Grvt-Account-Id", "acc_fb"),
      ],
      now,
      DEFAULT_SESSION_TTL_MS,
    )
    .unwrap();
    assert_eq!(
      fallback_creds.expires_at(),
      TimestampMs::new(now.as_millis() + DEFAULT_SESSION_TTL_MS)
    );

    // CookieSessionTracker default, refresh_lead_ms, credentials, and expired auth_headers.
    let mut tracker = CookieSessionTracker::default();
    assert_eq!(tracker.refresh_lead_ms(), DEFAULT_SESSION_REFRESH_LEAD_MS);
    assert!(tracker.credentials().is_none());
    assert!(tracker.auth_headers(now).is_none());
    tracker.update(fallback_creds);
    assert!(tracker.credentials().is_some());
    assert!(
      tracker
        .auth_headers(TimestampMs::new(now.as_millis() + DEFAULT_SESSION_TTL_MS))
        .is_none()
    );

    // TransferSignPayload negative amount overflow and invalid address errors.
    let usdt = Currency::new(CurrencyId::USDT, CurrencySymbol::from("USDT"), 6, 1_000_000);
    assert!(matches!(
      TransferSignPayload::try_new(
        Environment::Mainnet,
        "0x1111111111111111111111111111111111111111",
        SubAccountId::MAIN,
        "0x2222222222222222222222222222222222222222",
        SubAccountId::new(1),
        &usdt,
        -Decimal::ONE,
        Nonce::new(1),
        TimestampNs::new(100),
      ),
      Err(SigningError::ScalingOverflow(_))
    ));
    assert!(matches!(
      TransferSignPayload::try_new(
        Environment::Mainnet,
        "bad-addr",
        SubAccountId::MAIN,
        "0x2222222222222222222222222222222222222222",
        SubAccountId::new(1),
        &usdt,
        Decimal::ONE,
        Nonce::new(1),
        TimestampNs::new(100),
      ),
      Err(SigningError::InvalidEvmAddress(_))
    ));
    assert!(matches!(
      WalletLoginSignPayload::try_new(
        Environment::Mainnet,
        "0x1111111111111111111111111111111111111111",
        Nonce::new(1),
        TimestampNs::new(100),
        TimestampNs::new(100),
      ),
      Err(SigningError::ExpirationWindowExceeded)
    ));

    // ApiErrorResponse message and auth helpers.
    let api_resp = ApiErrorResponse::new(
      401,
      ApiError::new(ErrorCode::UNAUTHENTICATED, "need auth", 401),
    );
    assert_eq!(api_resp.message(), "need auth");
    assert!(api_resp.is_auth_error());
    assert!(!api_resp.is_rate_limit());
    assert_eq!(api_resp.status(), 401);
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_tests {
  use core::str::FromStr;
  use std::vec;

  use grvtcurl_types::{
    AccountId, ClientOrderId, CurrencySymbol, Decimal, Empty, ErrorCode, EvmAddress, HexBytes32,
    InstrumentName, KlineInterval, KlineType, Nonce, OrderId, SequenceNumber, SubAccountId,
    ThinVec, TimeInForce, TimestampNs, VaultId,
    rest::{
      account::{
        FillHistoryRequest, FundingPaymentHistoryRequest, GetAllInitialLeverageRequest,
        PositionsRequest, SetDeriskMmRatioRequest, SetInitialLeverageRequest,
        SubAccountHistoryRequest, SubAccountSummaryRequest,
      },
      auth::{ApiKeyLoginRequest, WalletLoginRequest},
      market::{
        AllInstrumentsRequest, FundingRateRequest, Instrument, InstrumentRequest,
        InstrumentsRequest, KlineRequest, MiniTickerRequest, OrderBookRequest, TickerRequest,
        TradeHistoryRequest, TradesRequest,
      },
      trading::{
        CancelAllOrdersRequest, CancelOnDisconnectRequest, CancelOrderRequest, CreateOrderRequest,
        Order, OrderLeg, OrderMetadata, OrderRequest, Signature,
      },
      transfer::{TransferRequest, WithdrawalRequest},
      vault::{
        VaultBurnTokensRequest, VaultInvestRequest, VaultInvestorSummaryRequest,
        VaultManagerInvestorHistoryRequest, VaultRedeemCancelRequest, VaultRedeemRequest,
        VaultRequest, VaultViewRedemptionQueueRequest,
      },
    },
    ws::{WsPushMessage, WsRateSelector, WsSelector, WsStream},
  };

  use crate::{
    AuthRequirement, BookApplyOutcome, DecodeError, Eip712OrderLeg, EncodeError, EndpointHost,
    HttpOperation, JsonCodec, L2BookState, SerdeJson, SigningError, StreamSubscription, WsEvent,
    WsOutbound, WsProtocolError, WsSession, WsSessionConfig,
    http::{
      account::{
        GetAggregatedAccountSummary, GetAllInitialLeverage, GetFillHistory,
        GetFundingAccountSummary, GetFundingPaymentHistory, GetPositions, GetSubAccountHistory,
        GetSubAccountSummary, SetDeriskMmRatio, SetInitialLeverage,
      },
      auth::{ApiKeyLogin, WalletLogin},
      market::{
        GetAllInstruments, GetCurrencies, GetFundingRate, GetInstrument, GetInstruments, GetKlines,
        GetMiniTicker, GetOrderBook, GetTicker, GetTradeHistory, GetTrades,
      },
      trading::{
        CancelAllOrders, CancelOnDisconnect, CancelOrder, CreateOrder, GetOpenOrders, GetOrder,
        GetOrderHistory,
      },
      transfer::{GetDepositHistory, GetTransferHistory, GetWithdrawalHistory, Transfer, Withdraw},
      vault::{
        GetVaultInvestorSummary, GetVaultManagerInvestorHistory, GetVaultRedemptionQueue,
        SubmitVaultAction,
      },
    },
  };

  fn sample_sig(v: u8) -> Signature {
    let mut hex64 = std::string::String::from("0x");
    for _ in 0..64 {
      hex64.push('a');
    }
    Signature::new(
      EvmAddress::try_new("0x1111111111111111111111111111111111111111").unwrap(),
      HexBytes32::try_new(&hex64).unwrap(),
      HexBytes32::try_new(&hex64).unwrap(),
      v,
      TimestampNs::new(1_800_000_000_000_000_000),
      Nonce::new(1),
    )
  }

  #[test]
  fn edge_auth_and_market_data_operations() {
    let codec = SerdeJson;

    assert!(
      ApiKeyLogin::new(ApiKeyLoginRequest::new("   "))
        .encode(&codec)
        .is_err()
    );
    let login = ApiKeyLogin::new(ApiKeyLoginRequest::new("my-api-key"));
    let req = login.encode(&codec).unwrap();
    assert_eq!(req.host(), EndpointHost::EdgeRest);
    assert_eq!(req.path(), "/auth/api_key/login");
    assert_eq!(req.auth(), AuthRequirement::Public);
    assert_eq!(
      login.decode(200, br#"{"location":""}"#, &codec).unwrap(),
      Empty
    );

    let bad_wallet = WalletLogin::new(WalletLoginRequest::new(
      EvmAddress::try_new("0x1111111111111111111111111111111111111111").unwrap(),
      sample_sig(26),
    ));
    assert!(matches!(
      bad_wallet.encode(&codec),
      Err(EncodeError::InvalidSignatureRecovery(_))
    ));
    let ok_wallet = WalletLogin::new(WalletLoginRequest::new(
      EvmAddress::try_new("0x1111111111111111111111111111111111111111").unwrap(),
      sample_sig(27),
    ));
    assert_eq!(
      ok_wallet.encode(&codec).unwrap().path(),
      "/auth/wallet/login"
    );

    // Market data endpoints.
    assert_eq!(
      GetCurrencies.encode(&codec).unwrap().path(),
      "/full/v1/currency"
    );
    let currencies = GetCurrencies
      .decode(
        200,
        br#"{"result":[{"id":3,"symbol":"USDT","balance_decimals":6,"quantity_multiplier":"1000000"}]}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(currencies.len(), 1);
    assert_eq!(currencies[0].symbol().as_str(), "USDT");

    assert_eq!(
      GetAllInstruments::new(AllInstrumentsRequest::new().with_is_active(true))
        .encode(&codec)
        .unwrap()
        .host(),
      EndpointHost::MarketDataRest
    );
    assert_eq!(
      GetInstrument::new(InstrumentRequest::new(InstrumentName::from(
        "BTC_USDT_Perp"
      )))
      .encode(&codec)
      .unwrap()
      .path(),
      "/full/v1/instrument"
    );
    assert_eq!(
      GetMiniTicker::new(MiniTickerRequest::new(InstrumentName::from(
        "BTC_USDT_Perp"
      )))
      .encode(&codec)
      .unwrap()
      .path(),
      "/full/v1/mini"
    );
    assert_eq!(
      GetTicker::new(TickerRequest::new(InstrumentName::from("BTC_USDT_Perp")))
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/ticker"
    );
    assert!(
      GetOrderBook::new(OrderBookRequest::new(
        InstrumentName::from("BTC_USDT_Perp"),
        0
      ))
      .encode(&codec)
      .is_err()
    );
    assert!(
      GetTrades::new(TradesRequest::new(InstrumentName::from("BTC_USDT_Perp"), 0))
        .encode(&codec)
        .is_err()
    );
    assert_eq!(
      GetTradeHistory::new(TradeHistoryRequest::new(InstrumentName::from(
        "BTC_USDT_Perp"
      )))
      .encode(&codec)
      .unwrap()
      .path(),
      "/full/v1/trade_history"
    );
    let klines_op = GetKlines::new(KlineRequest::new(
      InstrumentName::from("BTC_USDT_Perp"),
      KlineInterval::Ci5m,
      KlineType::Trade,
    ));
    assert_eq!(klines_op.encode(&codec).unwrap().path(), "/full/v1/kline");
    let page = klines_op
      .decode(200, br#"{"result":[],"next":"cursor_abc"}"#, &codec)
      .unwrap();
    assert_eq!(page.next_cursor().map(|c| c.as_str()), Some("cursor_abc"));

    assert_eq!(
      GetFundingRate::new(FundingRateRequest::new(InstrumentName::from(
        "BTC_USDT_Perp"
      )))
      .encode(&codec)
      .unwrap()
      .path(),
      "/full/v1/funding"
    );

    // Structured API error vs unstructured HTTP status error.
    let rate_err = GetCurrencies
      .decode(
        429,
        br#"{"code":1006,"message":"rate limit exceeded","status":429}"#,
        &codec,
      )
      .unwrap_err();
    match rate_err {
      DecodeError::Api(resp) => {
        assert_eq!(resp.code(), ErrorCode::RATE_LIMITED);
        assert!(resp.is_rate_limit());
        assert!(!resp.is_auth_error());
      }
      other => panic!("expected DecodeError::Api, got {other:?}"),
    }

    let raw_err = GetCurrencies
      .decode(502, b"bad gateway", &codec)
      .unwrap_err();
    assert!(matches!(raw_err, DecodeError::HttpStatus(e) if e.status() == 502));
  }

  #[test]
  fn trading_account_transfer_vault_and_leg_scaling() {
    let codec = SerdeJson;
    let sub = SubAccountId::new(8_289_849_667_772_468);
    let inst_name = InstrumentName::from("BTC_USDT_Perp");

    // Eip712OrderLeg scaling from real Instrument JSON.
    let inst: Instrument = codec
      .decode_slice(
        br#"{
          "instrument": "BTC_USDT_Perp",
          "instrument_hash": "0x030501",
          "base": "BTC",
          "quote": "USDT",
          "kind": "PERPETUAL",
          "venues": ["ORDERBOOK"],
          "settlement_period": "PERPETUAL",
          "base_decimals": 9,
          "quote_decimals": 6,
          "tick_size": "0.1",
          "min_size": "0.001",
          "create_time": "1700000000000000000",
          "max_position_size": "100"
        }"#,
      )
      .unwrap();
    let leg = OrderLeg::new(
      inst_name.clone(),
      Decimal::from_str("0.25").unwrap(),
      Decimal::from_str("95000.5").unwrap(),
      true,
    );
    let scaled_leg = Eip712OrderLeg::try_from_order_leg(&leg, &inst).unwrap();
    assert_eq!(scaled_leg.asset_id().as_str(), "0x030501");
    assert_eq!(scaled_leg.contract_size(), 250_000_000);
    assert_eq!(scaled_leg.limit_price(), 95_000_500_000_000);
    assert!(scaled_leg.is_buying_contract());

    // CreateOrder validation + encoding.
    let order = Order::new(
      sub,
      TimeInForce::GoodTillTime,
      ThinVec::from(vec![leg]),
      sample_sig(28),
      OrderMetadata::new(ClientOrderId::from("cli-1")),
    );
    let create_req = CreateOrder::new(CreateOrderRequest::new(order))
      .encode(&codec)
      .unwrap();
    assert_eq!(create_req.host(), EndpointHost::TradesRest);
    assert_eq!(create_req.path(), "/full/v1/create_order");
    assert!(create_req.requires_session_headers());
    assert!(create_req.requires_eip712_signature());
    assert!(!create_req.idempotent());

    // CancelOrder requires order_id/client_order_id and ttl <= 5000.
    assert!(
      CancelOrder::new(CancelOrderRequest::new(sub))
        .encode(&codec)
        .is_err()
    );
    assert!(
      CancelOrder::new(
        CancelOrderRequest::new(sub)
          .with_order_id(OrderId::from("0xabc"))
          .with_time_to_live_ms(5_001)
      )
      .encode(&codec)
      .is_err()
    );
    let cancel_op = CancelOrder::new(
      CancelOrderRequest::new(sub)
        .with_order_id(OrderId::from("0xabc"))
        .with_time_to_live_ms(1_000),
    );
    assert_eq!(
      cancel_op.encode(&codec).unwrap().path(),
      "/full/v1/cancel_order"
    );
    assert!(
      cancel_op
        .decode(200, br#"{"result":{"ack":true}}"#, &codec)
        .unwrap()
        .ack()
    );

    assert_eq!(
      CancelAllOrders::new(CancelAllOrdersRequest::new(sub))
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/cancel_all_orders"
    );
    assert_eq!(
      CancelOnDisconnect::new(CancelOnDisconnectRequest::new(sub))
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/cancel_on_disconnect"
    );
    assert!(
      GetOrder::new(OrderRequest::new(sub))
        .encode(&codec)
        .is_err()
    );
    assert_eq!(
      GetOrder::new(OrderRequest::new(sub).with_client_order_id(ClientOrderId::from("cli-1")))
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/order"
    );
    assert_eq!(
      GetOpenOrders::new(grvtcurl_types::rest::trading::OpenOrdersRequest::new(sub))
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/open_orders"
    );
    assert_eq!(
      GetOrderHistory::new(grvtcurl_types::rest::trading::OrderHistoryRequest::new(sub))
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/order_history"
    );

    // Account & risk endpoints.
    assert_eq!(
      GetPositions::new(PositionsRequest::new(sub))
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/positions"
    );
    assert_eq!(
      GetFillHistory::new(FillHistoryRequest::new(sub))
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/fill_history"
    );
    assert_eq!(
      GetFundingPaymentHistory::new(FundingPaymentHistoryRequest::new(sub))
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/funding_payment_history"
    );
    assert_eq!(
      GetSubAccountSummary::new(SubAccountSummaryRequest::new(sub))
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/account_summary"
    );
    assert_eq!(
      GetFundingAccountSummary.encode(&codec).unwrap().path(),
      "/full/v1/funding_account_summary"
    );
    assert_eq!(
      GetAggregatedAccountSummary.encode(&codec).unwrap().path(),
      "/full/v1/aggregated_account_summary"
    );
    assert!(
      SetDeriskMmRatio::new(SetDeriskMmRatioRequest::new(sub, Decimal::ZERO))
        .encode(&codec)
        .is_err()
    );
    assert_eq!(
      GetAllInitialLeverage::new(GetAllInitialLeverageRequest::new(sub))
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/get_all_initial_leverage"
    );
    assert!(
      SetInitialLeverage::new(SetInitialLeverageRequest::new(
        sub,
        inst_name.clone(),
        Decimal::ZERO
      ))
      .encode(&codec)
      .is_err()
    );
    assert_eq!(
      SetInitialLeverage::new(SetInitialLeverageRequest::new(sub, inst_name, Decimal::TEN))
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/set_initial_leverage"
    );

    // Transfer, Withdraw, and Vault endpoints.
    let xfer = Transfer::new(TransferRequest::new(
      AccountId::from("acc1"),
      SubAccountId::MAIN,
      AccountId::from("acc1"),
      sub,
      CurrencySymbol::from("USDT"),
      Decimal::TEN,
      sample_sig(27),
    ));
    assert_eq!(xfer.encode(&codec).unwrap().path(), "/full/v1/transfer");
    assert_eq!(
      GetTransferHistory::default().encode(&codec).unwrap().path(),
      "/full/v1/transfer_history"
    );
    assert_eq!(
      GetDepositHistory::default().encode(&codec).unwrap().path(),
      "/full/v1/deposit_history"
    );
    let withdraw = Withdraw::new(WithdrawalRequest::new(
      AccountId::from("acc1"),
      EvmAddress::try_new("0x2222222222222222222222222222222222222222").unwrap(),
      CurrencySymbol::from("USDT"),
      Decimal::TEN,
      sample_sig(28),
    ));
    assert_eq!(
      withdraw.encode(&codec).unwrap().path(),
      "/full/v1/withdrawal"
    );
    assert_eq!(
      GetWithdrawalHistory::default()
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/withdrawal_history"
    );

    let vault_cancel = SubmitVaultAction::new(VaultRequest::RedeemCancel(
      VaultRedeemCancelRequest::new(AccountId::from("acc1"), VaultId::from("v1")),
    ));
    let vreq = vault_cancel.encode(&codec).unwrap();
    assert_eq!(vreq.path(), "/full/v1/vault_redeem_cancel");
    assert_eq!(vreq.auth(), AuthRequirement::CookieSession);
    assert_eq!(
      GetVaultInvestorSummary::new(VaultInvestorSummaryRequest::new(
        AccountId::from("acc1"),
        VaultId::from("v1")
      ))
      .encode(&codec)
      .unwrap()
      .path(),
      "/full/v1/vault_investor_summary"
    );
    assert_eq!(
      GetVaultRedemptionQueue::new(VaultViewRedemptionQueueRequest::new(VaultId::from("v1")))
        .encode(&codec)
        .unwrap()
        .path(),
      "/full/v1/vault_view_redemption_queue"
    );
    assert_eq!(
      GetVaultManagerInvestorHistory::new(VaultManagerInvestorHistoryRequest::new(VaultId::from(
        "v1"
      )))
      .encode(&codec)
      .unwrap()
      .path(),
      "/full/v1/vault_manager_investor_history"
    );
  }

  #[test]
  fn l2_book_and_ws_session_state_machine() {
    let codec = SerdeJson;
    let inst = InstrumentName::from("BTC_USDT_Perp");
    let mut book = L2BookState::new(inst.clone());

    let snap_msg: WsPushMessage = codec
      .decode_slice(
        br#"{
          "stream": "v1.book.s",
          "selector": "BTC_USDT_Perp@500-10",
          "sequence_number": "0",
          "feed": {
            "event_time": "1700000000000000000",
            "instrument": "BTC_USDT_Perp",
            "bids": [{"price": "95000.0", "size": "1.5", "num_orders": 2}],
            "asks": [{"price": "95001.0", "size": "2.0", "num_orders": 1}]
          }
        }"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_push(&snap_msg),
      BookApplyOutcome::AppliedSnapshot
    );
    assert_eq!(book.last_sequence(), Some(SequenceNumber::ZERO));
    assert_eq!(book.spread(), Some(Decimal::from_str("1.0").unwrap()));

    let delta1: WsPushMessage = codec
      .decode_slice(
        br#"{
          "stream": "v1.book.d",
          "selector": "BTC_USDT_Perp@500",
          "sequence_number": "101",
          "prev_sequence_number": "100",
          "feed": {
            "event_time": "1700000001000000000",
            "instrument": "BTC_USDT_Perp",
            "bids": [{"price": "95000.0", "size": "0", "num_orders": 0}, {"price": "95000.5", "size": "3.0", "num_orders": 1}],
            "asks": []
          }
        }"#,
      )
      .unwrap();
    assert_eq!(book.apply_push(&delta1), BookApplyOutcome::AppliedDelta);
    assert_eq!(book.last_sequence(), Some(SequenceNumber::new(101)));
    assert_eq!(
      book.best_bid(),
      Some((
        Decimal::from_str("95000.5").unwrap(),
        Decimal::from_str("3.0").unwrap()
      ))
    );

    let gap_delta: WsPushMessage = codec
      .decode_slice(
        br#"{
          "stream": "v1.book.d",
          "selector": "BTC_USDT_Perp@500",
          "sequence_number": "105",
          "prev_sequence_number": "104",
          "feed": {
            "event_time": "1700000002000000000",
            "instrument": "BTC_USDT_Perp",
            "bids": [],
            "asks": []
          }
        }"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_push(&gap_delta),
      BookApplyOutcome::SequenceGap {
        expected_prev: SequenceNumber::new(101),
        received: SequenceNumber::new(104),
      }
    );
    assert!(!book.is_synced());

    // WsSession replay, ACK confirmation, sequence gap, Trade RPC ack, heartbeat.
    let cfg = WsSessionConfig::new().with_use_global_sequence_number(true);
    let mut session = WsSession::new(cfg);
    let sel = WsSelector::Rate(WsRateSelector::new(inst, 500));
    assert_eq!(
      session
        .subscribe(WsStream::BookDelta, [sel.clone()], &codec)
        .unwrap(),
      None
    );

    session.on_connected(1_000, &codec).unwrap();
    assert_eq!(session.poll_event(), Some(WsEvent::Connected));
    match session.poll_outbound().unwrap() {
      WsOutbound::SendText(txt) => {
        assert!(txt.as_str().contains("\"jsonrpc\":\"2.0\""));
        assert!(txt.as_str().contains("\"v1.book.d\""));
        assert!(txt.as_str().contains("BTC_USDT_Perp@500"));
        assert!(txt.as_str().contains("\"useGlobalSequenceNumber\":true"));
      }
      other => panic!("expected SendText, got {other:?}"),
    }

    session
      .on_text(
        r#"{"jsonrpc":"2.0","id":1,"method":"subscribe","result":{"stream":"v1.book.d","subs":["BTC_USDT_Perp@500"],"unsubs":[],"num_snapshots":[1],"first_sequence_number":["101"],"latest_sequence_number":["100"]}}"#,
        1_100,
        &codec,
      )
      .unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::SubscribeAck(_))
    ));
    let expected_sub = StreamSubscription::from_selector(WsStream::BookDelta, &sel);
    assert_eq!(
      session.confirmed_subscriptions(),
      core::slice::from_ref(&expected_sub)
    );

    // Two push frames with a sequence gap -> emits SequenceGap then Push.
    session
      .on_text(
        r#"{"stream":"v1.book.d","selector":"BTC_USDT_Perp@500","sequence_number":"101","prev_sequence_number":"100","feed":{"event_time":"1","instrument":"BTC_USDT_Perp","bids":[],"asks":[]}}"#,
        1_200,
        &codec,
      )
      .unwrap();
    assert!(matches!(session.poll_event(), Some(WsEvent::Push(_))));

    session
      .on_text(
        r#"{"stream":"v1.book.d","selector":"BTC_USDT_Perp@500","sequence_number":"105","prev_sequence_number":"104","feed":{"event_time":"2","instrument":"BTC_USDT_Perp","bids":[],"asks":[]}}"#,
        1_300,
        &codec,
      )
      .unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::SequenceGap { .. })
    ));
    assert!(matches!(session.poll_event(), Some(WsEvent::Push(_))));

    // Trade WS JSON-RPC cancel + ACK response.
    let cancel_id = session
      .send_cancel_order(
        CancelOrderRequest::new(SubAccountId::new(1)).with_order_id(OrderId::from("0x1")),
        &codec,
      )
      .unwrap();
    assert!(matches!(
      session.poll_outbound(),
      Some(WsOutbound::SendText(_))
    ));
    session
      .on_text(
        &std::format!(
          r#"{{"jsonrpc":"2.0","id":{},"result":{{"ack":true}}}}"#,
          cancel_id.get()
        ),
        1_400,
        &codec,
      )
      .unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::RpcAckResponse(_))
    ));

    // JSON-RPC error frame.
    session
      .on_text(
        r#"{"jsonrpc":"2.0","id":99,"error":{"code":1000,"message":"unauthenticated","status":401}}"#,
        1_500,
        &codec,
      )
      .unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::RpcError { .. })
    ));

    // Heartbeat ping -> timeout -> Reconnect.
    session.on_ping(b"ping".to_vec(), 2_000);
    assert_eq!(
      session.poll_outbound(),
      Some(WsOutbound::SendPong(b"ping".to_vec()))
    );
    session.tick(22_000);
    assert_eq!(session.poll_outbound(), Some(WsOutbound::SendPing));
    session.tick(32_000);
    assert_eq!(session.poll_outbound(), Some(WsOutbound::Reconnect));

    session.on_disconnected();
    assert_eq!(session.poll_event(), Some(WsEvent::Disconnected));
    assert_eq!(session.desired_subscriptions(), &[expected_sub]);
    assert!(session.confirmed_subscriptions().is_empty());
  }

  #[test]
  fn all_http_operations_decode_validation_and_leg_error_coverage() {
    let codec = SerdeJson;
    let sub = SubAccountId::new(8_289_849_667_772_468);
    let inst_name = InstrumentName::from("BTC_USDT_Perp");
    let inst_json = br#"{
      "instrument": "BTC_USDT_Perp",
      "instrument_hash": "0x030501",
      "base": "BTC",
      "quote": "USDT",
      "kind": "PERPETUAL",
      "venues": ["ORDERBOOK"],
      "settlement_period": "PERPETUAL",
      "base_decimals": 9,
      "quote_decimals": 6,
      "tick_size": "0.1",
      "min_size": "0.001",
      "create_time": "1700000000000000000",
      "max_position_size": "100"
    }"#;
    let inst: Instrument = codec.decode_slice(inst_json).unwrap();

    // Eip712OrderLeg::try_from_order_leg error paths: mismatched instrument, negative size/price.
    let wrong_inst_leg = OrderLeg::new(
      InstrumentName::from("ETH_USDT_Perp"),
      Decimal::ONE,
      Decimal::TEN,
      true,
    );
    assert!(matches!(
      Eip712OrderLeg::try_from_order_leg(&wrong_inst_leg, &inst),
      Err(SigningError::ScalingOverflow(_))
    ));
    let neg_size_leg = OrderLeg::new(inst_name.clone(), -Decimal::ONE, Decimal::TEN, true);
    assert!(matches!(
      Eip712OrderLeg::try_from_order_leg(&neg_size_leg, &inst),
      Err(SigningError::ScalingOverflow(_))
    ));
    let neg_price_leg = OrderLeg::new(inst_name.clone(), Decimal::ONE, -Decimal::ONE, true);
    assert!(matches!(
      Eip712OrderLeg::try_from_order_leg(&neg_price_leg, &inst),
      Err(SigningError::ScalingOverflow(_))
    ));

    // Auth decode ok & error branches.
    let api_login = ApiKeyLogin::new(ApiKeyLoginRequest::new("k"));
    assert!(
      api_login
        .decode(
          401,
          br#"{"code":1000,"message":"bad key","status":401}"#,
          &codec
        )
        .is_err()
    );
    let wallet_login = WalletLogin::new(WalletLoginRequest::new(
      EvmAddress::try_new("0x1111111111111111111111111111111111111111").unwrap(),
      sample_sig(27),
    ));
    assert_eq!(wallet_login.decode(200, b"{}", &codec).unwrap(), Empty);
    assert!(
      wallet_login
        .decode(
          400,
          br#"{"code":1003,"message":"expired","status":400}"#,
          &codec
        )
        .is_err()
    );

    // Market data encode & decode coverage.
    assert!(
      GetAllInstruments::default()
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .is_empty()
    );
    let get_insts = GetInstruments::new(InstrumentsRequest::default());
    assert_eq!(
      get_insts.encode(&codec).unwrap().path(),
      "/full/v1/instruments"
    );
    assert!(
      get_insts
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .is_empty()
    );
    let inst_env = std::format!(
      r#"{{"result":{}}}"#,
      core::str::from_utf8(inst_json).unwrap()
    );
    assert_eq!(
      GetInstrument::new(InstrumentRequest::new(inst_name.clone()))
        .decode(200, inst_env.as_bytes(), &codec)
        .unwrap()
        .instrument(),
      &inst_name
    );
    assert_eq!(
      GetMiniTicker::new(MiniTickerRequest::new(inst_name.clone()))
        .decode(
          200,
          br#"{"result":{"instrument":"BTC_USDT_Perp","mark_price":"92400.5"}}"#,
          &codec,
        )
        .unwrap()
        .mark_price(),
      Some(Decimal::from_str("92400.5").unwrap())
    );
    assert_eq!(
      GetTicker::new(TickerRequest::new(inst_name.clone()))
        .decode(
          200,
          br#"{"result":{"instrument":"BTC_USDT_Perp","mark_price":"92400.5"}}"#,
          &codec,
        )
        .unwrap()
        .mark_price(),
      Some(Decimal::from_str("92400.5").unwrap())
    );
    let book_op = GetOrderBook::new(OrderBookRequest::new(inst_name.clone(), 10));
    assert_eq!(book_op.encode(&codec).unwrap().path(), "/full/v1/book");
    assert_eq!(
      book_op
        .decode(
          200,
          br#"{"result":{"event_time":"1","instrument":"BTC_USDT_Perp","bids":[],"asks":[]}}"#,
          &codec,
        )
        .unwrap()
        .instrument(),
      &inst_name
    );
    let trades_op = GetTrades::new(TradesRequest::new(inst_name.clone(), 10));
    assert_eq!(trades_op.encode(&codec).unwrap().path(), "/full/v1/trade");
    assert!(
      trades_op
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .is_empty()
    );
    assert!(
      GetTradeHistory::new(TradeHistoryRequest::new(inst_name.clone()))
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .result()
        .is_empty()
    );
    assert!(
      GetKlines::new(KlineRequest::new(
        inst_name.clone(),
        KlineInterval::Ci5m,
        KlineType::Trade,
      ))
      .decode(500, b"boom", &codec)
      .is_err()
    );
    assert!(
      GetFundingRate::new(FundingRateRequest::new(inst_name.clone()))
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .result()
        .is_empty()
    );

    // Account operations encode & decode coverage.
    assert!(
      GetPositions::new(PositionsRequest::new(sub))
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .is_empty()
    );
    assert!(
      GetFillHistory::new(FillHistoryRequest::new(sub))
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .result()
        .is_empty()
    );
    assert!(
      GetFundingPaymentHistory::new(FundingPaymentHistoryRequest::new(sub))
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .result()
        .is_empty()
    );
    assert_eq!(
      GetSubAccountSummary::new(SubAccountSummaryRequest::new(sub))
        .decode(
          200,
          br#"{"result":{"event_time":"1","sub_account_id":"8289849667772468","margin_type":"SIMPLE_CROSS_MARGIN","settle_currency":"USDT","unrealized_pnl":"0","total_equity":"100","initial_margin":"0","maintenance_margin":"0","available_balance":"100"}}"#,
          &codec,
        )
        .unwrap()
        .sub_account_id(),
      sub
    );
    let sub_hist = GetSubAccountHistory::new(SubAccountHistoryRequest::new(sub));
    assert_eq!(
      sub_hist.encode(&codec).unwrap().path(),
      "/full/v1/account_history"
    );
    assert!(
      sub_hist
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .result()
        .is_empty()
    );
    assert_eq!(
      GetFundingAccountSummary
        .decode(
          200,
          br#"{"result":{"main_account_id":"acc1","total_equity":"100"}}"#,
          &codec,
        )
        .unwrap()
        .main_account_id()
        .as_str(),
      "acc1"
    );
    assert_eq!(
      GetAggregatedAccountSummary
        .decode(
          200,
          br#"{"result":{"main_account_id":"acc1","total_equity":"100"}}"#,
          &codec,
        )
        .unwrap()
        .main_account_id()
        .as_str(),
      "acc1"
    );
    let derisk_op = SetDeriskMmRatio::new(SetDeriskMmRatioRequest::new(sub, Decimal::from(2_u32)));
    assert_eq!(
      derisk_op.encode(&codec).unwrap().path(),
      "/full/v1/set_derisk_mm_ratio"
    );
    assert!(
      derisk_op
        .decode(200, br#"{"result":{"ack":true}}"#, &codec)
        .unwrap()
        .ack()
    );
    assert!(
      GetAllInitialLeverage::new(GetAllInitialLeverageRequest::new(sub))
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .is_empty()
    );
    assert!(
      SetInitialLeverage::new(SetInitialLeverageRequest::new(
        sub,
        inst_name.clone(),
        Decimal::TEN,
      ))
      .decode(200, br#"{"result":{"success":true}}"#, &codec)
      .unwrap()
      .success()
    );

    // Trading operations validation & decode coverage.
    let empty_legs_order = Order::new(
      sub,
      TimeInForce::GoodTillTime,
      ThinVec::empty(),
      sample_sig(28),
      OrderMetadata::new(ClientOrderId::from("cli-empty")),
    );
    assert!(matches!(
      CreateOrder::new(CreateOrderRequest::new(empty_legs_order)).encode(&codec),
      Err(EncodeError::InvalidParameter(_))
    ));
    let leg = OrderLeg::new(inst_name, Decimal::ONE, Decimal::TEN, true);
    let valid_order = Order::new(
      sub,
      TimeInForce::GoodTillTime,
      ThinVec::from(vec![leg]),
      sample_sig(28),
      OrderMetadata::new(ClientOrderId::from("cli-2")),
    );
    let order_bytes = codec.encode_vec(&valid_order).unwrap();
    let order_json = core::str::from_utf8(&order_bytes).unwrap();
    let order_env = std::format!(r#"{{"result":{order_json}}}"#);
    assert_eq!(
      CreateOrder::new(CreateOrderRequest::new(valid_order.clone()))
        .decode(200, order_env.as_bytes(), &codec)
        .unwrap(),
      valid_order
    );
    assert!(
      CancelAllOrders::new(CancelAllOrdersRequest::new(sub))
        .decode(200, br#"{"result":{"ack":true}}"#, &codec)
        .unwrap()
        .ack()
    );
    assert!(
      CancelOnDisconnect::new(CancelOnDisconnectRequest::new(sub))
        .decode(200, br#"{"result":{"ack":true}}"#, &codec)
        .unwrap()
        .ack()
    );
    assert_eq!(
      GetOrder::new(OrderRequest::new(sub).with_order_id(OrderId::from("0x1")))
        .decode(200, order_env.as_bytes(), &codec)
        .unwrap(),
      valid_order
    );
    assert!(
      GetOpenOrders::new(grvtcurl_types::rest::trading::OpenOrdersRequest::new(sub))
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .is_empty()
    );
    assert!(
      GetOrderHistory::new(grvtcurl_types::rest::trading::OrderHistoryRequest::new(sub))
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .result()
        .is_empty()
    );

    // Transfer & withdrawal operations validation & decode coverage.
    let bad_xfer = Transfer::new(TransferRequest::new(
      AccountId::from("acc1"),
      SubAccountId::MAIN,
      AccountId::from("acc1"),
      sub,
      CurrencySymbol::from("USDT"),
      Decimal::ZERO,
      sample_sig(27),
    ));
    assert!(matches!(
      bad_xfer.encode(&codec),
      Err(EncodeError::InvalidParameter(_))
    ));
    let ok_xfer = Transfer::new(TransferRequest::new(
      AccountId::from("acc1"),
      SubAccountId::MAIN,
      AccountId::from("acc1"),
      sub,
      CurrencySymbol::from("USDT"),
      Decimal::TEN,
      sample_sig(27),
    ));
    assert!(
      ok_xfer
        .decode(200, br#"{"result":{"ack":true,"tx_id":"tx-1"}}"#, &codec)
        .unwrap()
        .ack()
    );
    assert!(
      GetTransferHistory::default()
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .result()
        .is_empty()
    );
    assert!(
      GetDepositHistory::default()
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .result()
        .is_empty()
    );
    let bad_wd = Withdraw::new(WithdrawalRequest::new(
      AccountId::from("acc1"),
      EvmAddress::try_new("0x2222222222222222222222222222222222222222").unwrap(),
      CurrencySymbol::from("USDT"),
      Decimal::ZERO,
      sample_sig(28),
    ));
    assert!(matches!(
      bad_wd.encode(&codec),
      Err(EncodeError::InvalidParameter(_))
    ));
    let ok_wd = Withdraw::new(WithdrawalRequest::new(
      AccountId::from("acc1"),
      EvmAddress::try_new("0x2222222222222222222222222222222222222222").unwrap(),
      CurrencySymbol::from("USDT"),
      Decimal::TEN,
      sample_sig(28),
    ));
    assert!(
      ok_wd
        .decode(200, br#"{"result":{"ack":true}}"#, &codec)
        .unwrap()
        .ack()
    );
    assert!(
      GetWithdrawalHistory::default()
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .result()
        .is_empty()
    );

    // Vault operations validation, encode (Invest/BurnTokens/Redeem), and decode coverage.
    assert!(
      SubmitVaultAction::new(VaultRequest::Invest(VaultInvestRequest::new(
        AccountId::from("acc1"),
        VaultId::from("v1"),
        CurrencySymbol::from("USDT"),
        Decimal::ZERO,
        sample_sig(27),
      )))
      .encode(&codec)
      .is_err()
    );
    let v_invest = SubmitVaultAction::new(VaultRequest::Invest(VaultInvestRequest::new(
      AccountId::from("acc1"),
      VaultId::from("v1"),
      CurrencySymbol::from("USDT"),
      Decimal::TEN,
      sample_sig(27),
    )));
    assert_eq!(
      v_invest.encode(&codec).unwrap().path(),
      "/full/v1/vault_invest"
    );
    assert!(
      v_invest
        .decode(200, br#"{"result":{"ack":true}}"#, &codec)
        .unwrap()
        .ack()
    );

    assert!(
      SubmitVaultAction::new(VaultRequest::BurnTokens(VaultBurnTokensRequest::new(
        AccountId::from("acc1"),
        VaultId::from("v1"),
        CurrencySymbol::from("USDT"),
        Decimal::ZERO,
        sample_sig(27),
      )))
      .encode(&codec)
      .is_err()
    );
    assert_eq!(
      SubmitVaultAction::new(VaultRequest::BurnTokens(VaultBurnTokensRequest::new(
        AccountId::from("acc1"),
        VaultId::from("v1"),
        CurrencySymbol::from("USDT"),
        Decimal::TEN,
        sample_sig(27),
      )))
      .encode(&codec)
      .unwrap()
      .path(),
      "/full/v1/vault_burn_tokens"
    );

    assert!(
      SubmitVaultAction::new(VaultRequest::Redeem(VaultRedeemRequest::new(
        AccountId::from("acc1"),
        VaultId::from("v1"),
        CurrencySymbol::from("USDT"),
        Decimal::ZERO,
        sample_sig(27),
      )))
      .encode(&codec)
      .is_err()
    );
    assert_eq!(
      SubmitVaultAction::new(VaultRequest::Redeem(VaultRedeemRequest::new(
        AccountId::from("acc1"),
        VaultId::from("v1"),
        CurrencySymbol::from("USDT"),
        Decimal::TEN,
        sample_sig(27),
      )))
      .encode(&codec)
      .unwrap()
      .path(),
      "/full/v1/vault_redeem"
    );

    assert_eq!(
      GetVaultInvestorSummary::new(VaultInvestorSummaryRequest::new(
        AccountId::from("acc1"),
        VaultId::from("v1"),
      ))
      .decode(
        200,
        br#"{"result":{"vault_id":"v1","investor_id":"acc1","num_lp_tokens":"10","share_price":"1.05"}}"#,
        &codec,
      )
      .unwrap()
      .vault_id()
      .as_str(),
      "v1"
    );
    assert!(
      GetVaultRedemptionQueue::new(VaultViewRedemptionQueueRequest::new(VaultId::from("v1")))
        .decode(200, br#"{"result":[]}"#, &codec)
        .unwrap()
        .is_empty()
    );
    assert!(
      GetVaultManagerInvestorHistory::new(VaultManagerInvestorHistoryRequest::new(VaultId::from(
        "v1"
      )))
      .decode(200, br#"{"result":[]}"#, &codec)
      .unwrap()
      .result()
      .is_empty()
    );
  }

  #[test]
  fn l2_book_and_ws_session_edge_branches_coverage() {
    struct BadUtf8Codec;

    impl JsonCodec for BadUtf8Codec {
      fn encode_vec<T: serde::Serialize + ?Sized>(
        &self,
        _value: &T,
      ) -> Result<std::vec::Vec<u8>, tidecurl_utils::JsonError> {
        Ok(vec![0xff, 0xfe])
      }

      fn decode_slice<T: serde::de::DeserializeOwned>(
        &self,
        _bytes: &[u8],
      ) -> Result<T, tidecurl_utils::JsonError> {
        Err(tidecurl_utils::JsonError::new("unused"))
      }
    }

    let codec = SerdeJson;
    let inst = InstrumentName::from("BTC_USDT_Perp");
    let mut book = L2BookState::new(inst.clone());
    assert_eq!(book.instrument(), &inst);
    assert_eq!(book.book().bid_levels(), 0);
    assert_eq!(book.mid_price(), None);

    let delta_msg: WsPushMessage = codec
      .decode_slice(
        br#"{
          "stream": "v1.book.d",
          "selector": "BTC_USDT_Perp@500",
          "sequence_number": "10",
          "feed": {
            "event_time": "1",
            "instrument": "BTC_USDT_Perp",
            "bids": [{"price": "95000.0", "size": "1.0", "num_orders": 1}],
            "asks": [{"price": "95002.0", "size": "2.0", "num_orders": 1}]
          }
        }"#,
      )
      .unwrap();
    // Unsynced book ignores non-zero delta as AwaitingSnapshot.
    assert_eq!(
      book.apply_push(&delta_msg),
      BookApplyOutcome::AwaitingSnapshot
    );

    // Delta with sequence_number == 0 acts as a snapshot.
    let zero_delta: WsPushMessage = codec
      .decode_slice(
        br#"{
          "stream": "v1.book.d",
          "selector": "BTC_USDT_Perp@500",
          "sequence_number": "0",
          "feed": {
            "event_time": "1",
            "instrument": "BTC_USDT_Perp",
            "bids": [{"price": "95000.0", "size": "1.0", "num_orders": 1}],
            "asks": [{"price": "95002.0", "size": "2.0", "num_orders": 1}]
          }
        }"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_push(&zero_delta),
      BookApplyOutcome::AppliedSnapshot
    );
    assert_eq!(
      book.mid_price(),
      Some(Decimal::from_str("95001.0").unwrap())
    );
    assert_eq!(book.top_bids(5).len(), 1);
    assert_eq!(book.top_asks(5).len(), 1);

    // First delta after snapshot advances sequence to 10; next delta without prev_sequence uses
    // checked_next (11 ok, 15 gap).
    assert_eq!(book.apply_push(&delta_msg), BookApplyOutcome::AppliedDelta);
    let contiguous_no_prev: WsPushMessage = codec
      .decode_slice(
        br#"{
          "stream": "v1.book.d",
          "selector": "BTC_USDT_Perp@500",
          "sequence_number": "11",
          "feed": {"event_time": "2", "instrument": "BTC_USDT_Perp", "bids": [], "asks": []}
        }"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_push(&contiguous_no_prev),
      BookApplyOutcome::AppliedDelta
    );
    let gap_no_prev: WsPushMessage = codec
      .decode_slice(
        br#"{
          "stream": "v1.book.d",
          "selector": "BTC_USDT_Perp@500",
          "sequence_number": "15",
          "feed": {"event_time": "3", "instrument": "BTC_USDT_Perp", "bids": [], "asks": []}
        }"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_push(&gap_no_prev),
      BookApplyOutcome::SequenceGap {
        expected_prev: SequenceNumber::new(11),
        received: SequenceNumber::new(15),
      }
    );

    // Non-book push or different instrument is IgnoredOther.
    let mini_msg: WsPushMessage = codec
      .decode_slice(
        br#"{"stream":"v1.mini.d","selector":"BTC_USDT_Perp@500","sequence_number":"1","feed":{"mark_price":"95000.0"}}"#,
      )
      .unwrap();
    assert_eq!(book.apply_push(&mini_msg), BookApplyOutcome::IgnoredOther);
    let other_inst: WsPushMessage = codec
      .decode_slice(
        br#"{"stream":"v1.book.s","selector":"ETH_USDT_Perp@500-10","sequence_number":"0","feed":{"event_time":"1","instrument":"ETH_USDT_Perp","bids":[],"asks":[]}}"#,
      )
      .unwrap();
    assert_eq!(book.apply_push(&other_inst), BookApplyOutcome::IgnoredOther);

    // WsSession edge branches.
    let mut session = WsSession::new(WsSessionConfig::default());
    assert!(!session.is_connected());
    assert!(!session.config().use_global_sequence_number());
    // Tick while disconnected is a no-op.
    session.tick(50_000);
    assert_eq!(session.poll_outbound(), None);

    let sel1 = WsSelector::Rate(WsRateSelector::new(inst.clone(), 500));
    let sel2 = WsSelector::Rate(WsRateSelector::new(
      InstrumentName::from("ETH_USDT_Perp"),
      500,
    ));
    // Unsubscribe while disconnected returns None.
    assert_eq!(
      session
        .unsubscribe(WsStream::BookDelta, [sel1.clone()], &codec)
        .unwrap(),
      None
    );

    session.on_connected(1_000, &codec).unwrap();
    assert!(session.is_connected());
    assert_eq!(session.poll_event(), Some(WsEvent::Connected));

    // Subscribe while connected -> Some(id); duplicate subscribe -> None.
    let sub_id = session
      .subscribe(WsStream::BookDelta, [sel1.clone()], &codec)
      .unwrap();
    assert!(sub_id.is_some());
    assert!(matches!(
      session.poll_outbound(),
      Some(WsOutbound::SendText(_))
    ));
    assert_eq!(
      session
        .subscribe(WsStream::BookDelta, [sel1.clone()], &codec)
        .unwrap(),
      None
    );

    // Unsubscribe unknown selector -> None; known selector -> Some(id).
    assert_eq!(
      session
        .unsubscribe(WsStream::BookDelta, [sel2], &codec)
        .unwrap(),
      None
    );
    let unsub_id = session
      .unsubscribe(WsStream::BookDelta, [sel1], &codec)
      .unwrap();
    assert!(unsub_id.is_some());
    assert!(matches!(
      session.poll_outbound(),
      Some(WsOutbound::SendText(_))
    ));

    // Whitespace-only text frame is ignored.
    session.on_text("   \r\n  ", 1_100, &codec).unwrap();
    assert_eq!(session.poll_event(), None);
    session.on_pong(1_150);

    // SubscribeAck containing an undesired sub and an unsub entry.
    session
      .on_text(
        r#"{"jsonrpc":"2.0","id":1,"method":"subscribe","result":{"stream":"v1.book.d","subs":["UNKNOWN@500"],"unsubs":["BTC_USDT_Perp@500"]}}"#,
        1_200,
        &codec,
      )
      .unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::SubscribeAck(_))
    ));

    // Snapshot push (sequence_number == "0") tracked by track_push_sequence.
    session
      .on_text(
        r#"{"stream":"v1.book.s","selector":"BTC_USDT_Perp@500-10","sequence_number":"0","feed":{"event_time":"1","instrument":"BTC_USDT_Perp","bids":[],"asks":[]}}"#,
        1_250,
        &codec,
      )
      .unwrap();
    assert!(matches!(session.poll_event(), Some(WsEvent::Push(_))));

    // Trade WS RPC send helpers (create_order invalid/valid, cancel_all, cancel_on_disconnect).
    let sub_acc = SubAccountId::new(1);
    let leg = OrderLeg::new(inst, Decimal::ONE, Decimal::TEN, true);
    let bad_order = Order::new(
      sub_acc,
      TimeInForce::GoodTillTime,
      ThinVec::from(vec![leg.clone()]),
      sample_sig(26),
      OrderMetadata::new(ClientOrderId::from("c-bad")),
    );
    assert!(
      session
        .send_create_order(CreateOrderRequest::new(bad_order), &codec)
        .is_err()
    );
    let ok_order = Order::new(
      sub_acc,
      TimeInForce::GoodTillTime,
      ThinVec::from(vec![leg]),
      sample_sig(28),
      OrderMetadata::new(ClientOrderId::from("c-ok")),
    );
    let create_id = session
      .send_create_order(CreateOrderRequest::new(ok_order.clone()), &codec)
      .unwrap();
    assert!(matches!(
      session.poll_outbound(),
      Some(WsOutbound::SendText(_))
    ));
    let _ = session
      .send_cancel_all_orders(CancelAllOrdersRequest::new(sub_acc), &codec)
      .unwrap();
    assert!(matches!(
      session.poll_outbound(),
      Some(WsOutbound::SendText(_))
    ));
    let _ = session
      .send_cancel_on_disconnect(CancelOnDisconnectRequest::new(sub_acc), &codec)
      .unwrap();
    assert!(matches!(
      session.poll_outbound(),
      Some(WsOutbound::SendText(_))
    ));

    // Non-UTF-8 codec output rejected with DecodeError::InvalidUtf8.
    assert!(matches!(
      session.send_cancel_all_orders(CancelAllOrdersRequest::new(sub_acc), &BadUtf8Codec),
      Err(WsProtocolError::Decode(DecodeError::InvalidUtf8(_)))
    ));

    // Trade WS RpcOrderResponse success + RpcError fallbacks on Order and Ack frames + unrecognized.
    let order_bytes = codec.encode_vec(&ok_order).unwrap();
    let order_str = core::str::from_utf8(&order_bytes).unwrap();
    let cid = create_id.get();
    let order_ok_frame = std::format!(
      r#"{{"jsonrpc":"2.0","id":{cid},"method":"v1/create_order","result":{order_str}}}"#
    );
    session.on_text(&order_ok_frame, 1_300, &codec).unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::RpcOrderResponse(_))
    ));

    let order_err_frame = std::format!(
      r#"{{"jsonrpc":"2.0","id":20,"result":{order_str},"error":{{"code":1003,"message":"order err","status":400}}}}"#
    );
    session.on_text(&order_err_frame, 1_310, &codec).unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::RpcError { .. })
    ));

    let ack_err_frame = r#"{"jsonrpc":"2.0","id":21,"result":{"ack":true},"error":{"code":1003,"message":"ack err","status":400}}"#;
    session.on_text(ack_err_frame, 1_320, &codec).unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::RpcError { .. })
    ));

    // JSON-RPC frame with neither result nor error, and malformed JSON.
    assert!(
      session
        .on_text(r#"{"jsonrpc":"2.0","id":22}"#, 1_330, &codec)
        .is_err()
    );
    assert!(session.on_text("not-json", 1_340, &codec).is_err());
  }
}
