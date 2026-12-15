# Changelog

All notable changes to this crate are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it. `ci/changelog.sh` checks this structure on every pull
request, and `release.yml` publishes the released section as the GitHub Release notes.

## Unreleased

### Added

- Initialize the three-crate `grvtcurl` workspace (`grvtcurl-types`, `grvtcurl-proto`, `grvtcurl`) and CI workflows.
- Implement Layer 0 `grvtcurl-types` (`no_std` core + independent `alloc` and `std` tiers, `#![forbid(unsafe_code)]`, native `packvec` `ThinVec<T>` and `Utf8Bytes`, `vitrina::View`, lossless `Decimal` with exact EIP-712 fixed-point floor scaling, `serde`, and `strict-serde`) covering GRVT `full/v1` and opt-in `lite/v1` REST market data, Edge auth/session models, sub-accounts, RFQ and Builder Fee orders (`NonZeroAddress` + `BuilderFeeSpec`), positions/fills/funding/transfers/vaults, and JSON-RPC 2.0 WebSocket request/ACK/push frames (with out-of-order key buffering) plus offline unit tests.
