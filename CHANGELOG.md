# Changelog

All notable changes to this crate are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it. `ci/changelog.sh` checks this structure on every pull
request, and `release.yml` publishes the released section as the GitHub Release notes.

## Unreleased

### Fixed

- **Breaking (`grvtcurl-types`):** widen `CurrencyId` from `u8` to `u32` so live GRVT currency identifiers above `255` (such as `256` for `GHYLD` on Mainnet and `65535` on Testnet) deserialize without overflow.
- **Breaking (`grvtcurl-types`):** align `Instrument`, `Ticker`, `LiteTicker`, `FundingRate`, and market-data enums with live GRVT Mainnet and Testnet wire responses under `strict-serde`:
  - `Instrument::settlement_period` and `Instrument::max_position_size` are now `Option<_>` (omitted on `SPOT_SWAP` instruments), and `Instrument` gains optional `guaranteed_exit_band`, `spread_penalty_tolerance`, `funding_cap_adjustment_time`, `funding_cap_adjustment_value`, and `triple_swap_day` (`DayOfWeek`).
  - `FundingRate::funding_rate` is now `Option<Decimal>` (omitted on `STABLE_PERP` instruments), and `FundingRate` gains optional `funding_type` (`FundingType`), `funding_rate_long_apr_pct`, `funding_rate_short_apr_pct`, and `funding_multiplier`.
  - `Ticker` and `LiteTicker` gain optional `long_open_interest` (`lo`), `short_open_interest` (`so`), `funding_rate_long_apr_pct` (`fr3`), and `funding_rate_short_apr_pct` (`fr4`).
  - Add `DayOfWeek`, `FundingType`, `Kind::SpotSwap`, `AssetClass::{Fx, EquityNasdaq, EquityNyse, EquityKrx, CommodityCme, PreIpo}`, `InstrumentStatus::{Maintenance, Pending}`, and `MarketSession::{AfterMarket, Close}`.

### Changed

- **Breaking (`grvtcurl::http`):** preserve the full HTTP response (status, version, headers, and raw body on failure) across typed HTTP calls:
  - `HttpClientError::Decode` now wraps `FailedResponse<DecodeError>` (re-exported at `grvtcurl::FailedResponse` and `grvtcurl::http::FailedResponse`); bare `DecodeError` no longer converts into `HttpClientError`.
  - `SyncHttpClient` and `AsyncHttpClient` methods `execute`, `execute_with_codec`, `login_api_key`, and `login_wallet` now return `Result<http::Response<T>, HttpClientError<E>>` (`.into_body()` yields the decoded value) and decode exclusively through `RawHttpResponse::decode_with` (including login session header extraction). `send_encoded` is unchanged.
  - `parse_rate_limit_headers` and `parse_session_response` now accept `&http::HeaderMap` so they work on `http::Response::headers()`, `FailedResponse::response().headers()`, and `RawHttpResponse::headers()` alike.

### Added

- Add live public Market Data wire integration tests (`grvtcurl/tests/live_wire.rs`), exhaustive offline `HttpOperation` and public WebSocket stream coverage guard (`grvtcurl/tests/live_coverage_guard.rs`), sanitized live wire regression fixtures (`grvtcurl-types/tests/live_fixtures.rs`), and the `.github/workflows/live-public.yml` workflow exercising sync and async REST/WebSocket transports under `strict-serde` against GRVT Testnet and Mainnet.
- Initialize the three-crate `grvtcurl` workspace (`grvtcurl-types`, `grvtcurl-proto`, `grvtcurl`) and CI workflows.
- Implement Layer 0 `grvtcurl-types` (`no_std` core + independent `alloc` and `std` tiers, `#![forbid(unsafe_code)]`, native `packvec` `ThinVec<T>` and `Utf8Bytes`, `vitrina::View`, lossless `Decimal` with exact EIP-712 fixed-point floor scaling, `serde`, and `strict-serde`) covering GRVT `full/v1` and opt-in `lite/v1` REST market data, Edge auth/session models, sub-accounts, RFQ and Builder Fee orders (`NonZeroAddress` + `BuilderFeeSpec`), positions/fills/funding/transfers/vaults, and JSON-RPC 2.0 WebSocket request/ACK/push frames (with out-of-order key buffering) plus offline unit tests.
- Implement Layer 1A `grvtcurl-proto` built on `tidecurl-utils` (`no_std` core + independent `alloc` and `std` tiers, `#![forbid(unsafe_code)]`, zero crypto): multi-host validated REST/WS endpoints (`edge`, `market-data`, `trades`, `/ws/full` and `/ws/lite`), `gravity` cookie + `X-Grvt-Account-Id` session parsing and refresh state machine, zero-crypto EIP-712 `Order`/`OrderWithBuilderFee`/`Transfer`/`WalletLogin` signing seams with exact fixed-point floor scaling, typed `HttpOperation` suite across Edge auth, Market Data, Trading, Account, Transfer, and Vault endpoints, sliding-window rate-limit budgets, deterministic L2 order book state, and JSON-RPC 2.0 WebSocket session state machine with sequence-gap detection and subscription replay.
- Implement Layer 2 HTTP and WebSocket clients in `grvtcurl` built on `tidecurl-transport` (`0.0.1`), gated behind optional features (`transport`, `ureq`, `reqwest`, `tungstenite`, `tokio-tungstenite`) while preserving pure `no_std` and independent `alloc` / `std` tiers:
  - `grvtcurl::http`: `SyncHttpClient<T>`, `AsyncHttpClient<T>`, `UreqHttpClient`, `ReqwestHttpClient`, `build_raw_request`, `parse_session_response`, `parse_rate_limit_headers`, and `HttpClientError<E>` with multi-host routing (`edge`, `market-data`, `trades`), Edge `api_key`/`wallet` login helpers, and redacted `gravity` cookie + `X-Grvt-Account-Id` session attachment.
  - `grvtcurl::ws`: `SyncWsClient<T>`, `AsyncWsClient<T>`, `TungsteniteWsClient`, `TokioTungsteniteWsClient`, `WsEndpoint`, `WsClientOptions`, `build_connect_options`, and `WsClientError<E>` supporting `/ws/full` and `/ws/lite` Market Data and authenticated Trade Data JSON-RPC 2.0 streams, Trade WS order/cancel RPCs, RFC 6455 Ping/Pong handling, and monotonic heartbeat timers.
