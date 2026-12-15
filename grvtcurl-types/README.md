<div align="center">

<h1>grvtcurl-types</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**Pure `no_std` wire data models and `serde` codecs for GRVT.**

Typed models for GRVT's REST and WebSocket APIs with zero HTTP transport, I/O runtime, or cryptographic dependencies.

</div>

---

## What it is

`grvtcurl-types` holds the pure Layer 0 wire data models for GRVT: strongly-typed identifiers, closed and open enumerations, lossless base-10 decimals, full/v1 REST and WebSocket models (instruments, tickers, depth, funding, orders, RFQ, Builder Fee, sub-accounts, transfers).

The crate uses `#![forbid(unsafe_code)]`, supports `no_std` with independent `alloc` and `std`
tiers, and contains no sockets, HTTP client, async runtime, or signing dependencies.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## License

`grvtcurl-types` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](../LICENSE-APACHE), [LICENSE-MIT](../LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[github-badge]: https://img.shields.io/badge/github-tidesift%2Fgrvtcurl-581C87?style=flat-square&logo=github&logoColor=C084FC&labelColor=130E1F
[crates-badge]: https://img.shields.io/crates/v/grvtcurl-types?style=flat-square&logo=rust&logoColor=C084FC&label=crates.io&labelColor=130E1F&color=9333EA
[docs-badge]: https://img.shields.io/docsrs/grvtcurl-types?style=flat-square&logo=docsdotrs&logoColor=C084FC&label=docs.rs&labelColor=130E1F&color=7E22CE
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/grvtcurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=C084FC&label=ci&labelColor=130E1F
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/grvtcurl?style=flat-square&logo=codecov&logoColor=A855F7&label=coverage&labelColor=130E1F
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-2F2046?style=flat-square&labelColor=130E1F

[github-url]: https://github.com/tidesift/grvtcurl
[crates-url]: https://crates.io/crates/grvtcurl-types
[docs-url]: https://docs.rs/grvtcurl-types
[ci-url]: https://github.com/tidesift/grvtcurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/grvtcurl
