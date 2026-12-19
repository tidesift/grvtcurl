<div align="center">

<h1>grvtcurl</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**A Sans-I/O GRVT API client family for Rust.**

Pure `no_std` wire data models, transport-blind REST & WebSocket protocol and zkSync EIP-712 signing cores, pluggable HTTP & WebSocket drivers, and an optional CLI.

</div>

---

## Introduction

`grvtcurl` splits GRVT's wire models and protocol logic from I/O using a flat three-crate Sans-I/O
workspace architecture covering hybrid CLOB + RFQ perpetuals across crypto, commodities, and equities, sub-accounts, Builder Fee orders, and session/EIP-712 signing:

| Crate | Role |
|-------|------|
| [`grvtcurl`] | Umbrella facade re-exporting `grvtcurl-types`, `grvtcurl-proto`, and optional `tidecurl-transport` sync/async HTTP (`ureq` / `reqwest`) and WebSocket JSON-RPC 2.0 (`tungstenite` / `tokio-tungstenite`) clients |
| [`grvtcurl-proto`] | Transport-blind Sans-I/O protocol core (endpoint resolution across Edge/MarketData/Trades hosts, typed full/lite REST codecs, cookie session lifecycle, WS state machines, and EIP-712 signing) |
| [`grvtcurl-types`] | Pure `no_std` wire data models and `serde` / `strict-serde` codecs for GRVT's REST and WebSocket APIs |

## Status

**Pre-release (`0.0.1`).** Under active development; the public API may change before `1.0`.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## Disclaimer

This project is an independent, unofficial open-source SDK developed by the TideSift Authors. It is not affiliated with, endorsed by, sponsored by, or officially connected to GRVT or any of its affiliates. All product names, trademarks, and registered trademarks are the property of their respective owners.

This software is provided "as is" and "as available", without warranty of any kind, express or implied, including but not limited to warranties of merchantability, fitness for a particular purpose, accuracy, reliability, or uninterrupted operation.

Digital asset, perpetual futures, and derivatives trading involve substantial risk of loss and are not suitable for every user. You are solely responsible for your API credentials, private keys, trading strategies, order execution, risk management, and compliance with GRVT's terms of service and applicable laws and regulations in your jurisdiction. Test thoroughly on testnet (where available) or with small amounts before using real funds.

Nothing in this repository constitutes financial, investment, legal, or tax advice. To the maximum extent permitted by applicable law, the authors and contributors shall not be liable for any direct, indirect, incidental, special, consequential, or punitive damages, including trading losses, missed executions, liquidations, or loss of funds or data, arising out of or in connection with the use of or inability to use this software, even if advised of the possibility of such damages.

## License

`grvtcurl` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](LICENSE-APACHE), [LICENSE-MIT](LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[`grvtcurl`]: https://crates.io/crates/grvtcurl
[`grvtcurl-proto`]: https://crates.io/crates/grvtcurl-proto
[`grvtcurl-types`]: https://crates.io/crates/grvtcurl-types
[github-badge]: https://img.shields.io/badge/github-tidesift%2Fgrvtcurl-581C87?style=flat-square&logo=github&logoColor=C084FC&labelColor=130E1F
[crates-badge]: https://img.shields.io/crates/v/grvtcurl?style=flat-square&logo=rust&logoColor=C084FC&label=crates.io&labelColor=130E1F&color=9333EA
[docs-badge]: https://img.shields.io/docsrs/grvtcurl?style=flat-square&logo=docsdotrs&logoColor=C084FC&label=docs.rs&labelColor=130E1F&color=7E22CE
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/grvtcurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=C084FC&label=ci&labelColor=130E1F
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/grvtcurl?style=flat-square&logo=codecov&logoColor=A855F7&label=coverage&labelColor=130E1F
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-2F2046?style=flat-square&labelColor=130E1F

[github-url]: https://github.com/tidesift/grvtcurl
[crates-url]: https://crates.io/crates/grvtcurl
[docs-url]: https://docs.rs/grvtcurl
[ci-url]: https://github.com/tidesift/grvtcurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/grvtcurl
