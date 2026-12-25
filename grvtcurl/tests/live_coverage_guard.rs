//! Offline regression guard verifying every `HttpOperation` in `grvtcurl-proto` is classified into
//! exactly one of three disjoint buckets — public live reads (`LIVE_PUBLIC_READ_OPS`),
//! account-required operations (`ACCOUNT_REQUIRED_OPS`), or explicitly excluded mutating
//! operations (`EXCLUDED_OPS`) — and that `tests/live_wire.rs` exercises every public REST
//! operation and public WebSocket stream while never calling account-required or excluded
//! operations.

#![cfg(all(feature = "std", not(miri)))]

use std::{
  collections::{BTreeMap, BTreeSet},
  fs,
  path::{Path, PathBuf},
};

/// Public Market Data REST read operations exercised in `tier0_public_rest_strict_serde` (and
/// `pick_active_perp_instrument`).
const LIVE_PUBLIC_READ_OPS: &[&str] = &[
  "GetAllInstruments",
  "GetCurrencies",
  "GetFundingRate",
  "GetInstrument",
  "GetInstruments",
  "GetKlines",
  "GetMiniTicker",
  "GetOrderBook",
  "GetTicker",
  "GetTradeHistory",
  "GetTrades",
];

/// Operations that require a GRVT account (Edge login credentials or an authenticated Trade Data
/// `gravity` cookie + `X-Grvt-Account-Id` session). Never called in zero-secret Tier 0 suites.
const ACCOUNT_REQUIRED_OPS: &[&str] = &[
  "ApiKeyLogin",
  "GetAggregatedAccountSummary",
  "GetAllInitialLeverage",
  "GetDepositHistory",
  "GetFillHistory",
  "GetFundingAccountSummary",
  "GetFundingPaymentHistory",
  "GetOpenOrders",
  "GetOrder",
  "GetOrderHistory",
  "GetPositions",
  "GetSubAccountHistory",
  "GetSubAccountSummary",
  "GetTransferHistory",
  "GetVaultInvestorSummary",
  "GetVaultManagerInvestorHistory",
  "GetVaultRedemptionQueue",
  "GetWithdrawalHistory",
  "WalletLogin",
];

/// Mutating operations intentionally excluded from live read suites, with explicit reasons.
const EXCLUDED_OPS: &[(&str, &str)] = &[
  (
    "CancelAllOrders",
    "mutating POST: cancels all open orders on an authenticated sub-account",
  ),
  (
    "CancelOnDisconnect",
    "mutating POST: arms or modifies the dead-man's-switch countdown on an authenticated sub-account",
  ),
  (
    "CancelOrder",
    "mutating POST: cancels an order on an authenticated sub-account",
  ),
  (
    "CreateOrder",
    "mutating POST: submits an EIP-712 signed live order",
  ),
  (
    "SetDeriskMmRatio",
    "mutating POST: updates a sub-account's de-risk maintenance margin ratio",
  ),
  (
    "SetInitialLeverage",
    "mutating POST: updates initial leverage configuration for a sub-account and instrument",
  ),
  (
    "SubmitVaultAction",
    "mutating POST: submits signed vault invest, burn, redeem, or redeem-cancel requests",
  ),
  (
    "Transfer",
    "mutating POST: submits an EIP-712 signed internal fund transfer",
  ),
  (
    "Withdraw",
    "mutating POST: submits an EIP-712 signed L1 Ethereum withdrawal",
  ),
];

/// All 8 public Market Data WebSocket `WsStream` variants exercised in
/// `tier0_public_ws_subscribe_and_unsubscribe_strict_serde`.
const LIVE_PUBLIC_WS_STREAMS: &[&str] = &[
  "MiniSnapshot",
  "MiniDelta",
  "TickerSnapshot",
  "TickerDelta",
  "BookSnapshot",
  "BookDelta",
  "Trade",
  "Candle",
];

#[derive(Debug, PartialEq, Eq)]
enum Tok {
  Ident(String),
  Punct(char),
}

fn is_ident_start(b: u8) -> bool {
  b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
  b.is_ascii_alphanumeric() || b == b'_'
}

/// Tokenizes Rust source into identifiers and single-character punctuation while stripping line
/// comments, nested block comments, normal/byte/raw string literals, and char literals.
fn tokenize(src: &str) -> Vec<Tok> {
  let bytes = src.as_bytes();
  let mut out = Vec::new();
  let mut i = 0usize;

  while i < bytes.len() {
    let b = bytes[i];

    if b.is_ascii_whitespace() {
      i += 1;
      continue;
    }

    // Line comment
    if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
      i += 2;
      while i < bytes.len() && bytes[i] != b'\n' {
        i += 1;
      }
      continue;
    }

    // Nested block comment
    if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
      i += 2;
      let mut depth = 1usize;
      while i < bytes.len() && depth > 0 {
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
          depth += 1;
          i += 2;
        } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
          depth -= 1;
          i += 2;
        } else {
          i += 1;
        }
      }
      continue;
    }

    // Raw string literal: r"...", r#"..."#, br#"..."#, cr#"..."#
    if let Some(after_raw) = try_skip_raw_string(bytes, i) {
      i = after_raw;
      continue;
    }

    // Byte / C string literal: b"...", c"..."
    if matches!(b, b'b' | b'c') && bytes.get(i + 1) == Some(&b'"') {
      i = skip_quoted_string(bytes, i + 1);
      continue;
    }

    // Normal string literal: "..."
    if b == b'"' {
      i = skip_quoted_string(bytes, i);
      continue;
    }

    // Byte char literal: b'...'
    if b == b'b' && bytes.get(i + 1) == Some(&b'\'') {
      i = skip_char_literal(src, i + 1);
      continue;
    }

    // Char literal vs lifetime ('a)
    if b == b'\'' {
      if let Some(after_char) = try_skip_char_literal(src, i) {
        i = after_char;
      } else {
        out.push(Tok::Punct('\''));
        i += 1;
      }
      continue;
    }

    // Identifier
    if is_ident_start(b) {
      let start = i;
      i += 1;
      while i < bytes.len() && is_ident_continue(bytes[i]) {
        i += 1;
      }
      out.push(Tok::Ident(src[start..i].to_owned()));
      continue;
    }

    // Non-ASCII character
    if !b.is_ascii() {
      if let Some(ch) = src[i..].chars().next() {
        i += ch.len_utf8();
      } else {
        i += 1;
      }
      continue;
    }

    out.push(Tok::Punct(char::from(b)));
    i += 1;
  }

  out
}

fn try_skip_raw_string(bytes: &[u8], start: usize) -> Option<usize> {
  let r_pos = match bytes[start] {
    b'r' => start,
    b'b' | b'c' if bytes.get(start + 1) == Some(&b'r') => start + 1,
    _ => return None,
  };
  let mut j = r_pos + 1;
  while bytes.get(j) == Some(&b'#') {
    j += 1;
  }
  if bytes.get(j) != Some(&b'"') {
    return None;
  }
  let hashes = j - (r_pos + 1);
  j += 1;
  while j < bytes.len() {
    if bytes[j] == b'"' {
      let mut matched = 0usize;
      while matched < hashes && bytes.get(j + 1 + matched) == Some(&b'#') {
        matched += 1;
      }
      if matched == hashes {
        return Some(j + 1 + hashes);
      }
    }
    j += 1;
  }
  Some(bytes.len())
}

fn skip_quoted_string(bytes: &[u8], quote_pos: usize) -> usize {
  let mut i = quote_pos + 1;
  while i < bytes.len() {
    if bytes[i] == b'\\' {
      i = (i + 2).min(bytes.len());
    } else if bytes[i] == b'"' {
      return i + 1;
    } else {
      i += 1;
    }
  }
  bytes.len()
}

fn try_skip_char_literal(src: &str, quote_pos: usize) -> Option<usize> {
  let bytes = src.as_bytes();
  let next = *bytes.get(quote_pos + 1)?;
  if next == b'\\' {
    return Some(skip_char_literal(src, quote_pos));
  }
  let ch = src[quote_pos + 1..].chars().next()?;
  let closing = quote_pos + 1 + ch.len_utf8();
  if bytes.get(closing) == Some(&b'\'') {
    Some(closing + 1)
  } else {
    None
  }
}

fn skip_char_literal(src: &str, quote_pos: usize) -> usize {
  let bytes = src.as_bytes();
  let mut i = quote_pos + 1;
  while i < bytes.len() {
    if bytes[i] == b'\\' {
      i = (i + 2).min(bytes.len());
    } else if bytes[i] == b'\'' {
      return i + 1;
    } else {
      i += 1;
    }
  }
  bytes.len()
}

/// Extracts all concrete `impl HttpOperation for <Name> {` type names from Rust source.
fn extract_concrete_http_operations(src: &str) -> Vec<String> {
  let tokens = tokenize(src);
  let mut ops = Vec::new();
  let mut i = 0usize;
  while i + 4 < tokens.len() {
    if matches!(&tokens[i], Tok::Ident(id) if id == "impl")
      && matches!(&tokens[i + 1], Tok::Ident(id) if id == "HttpOperation")
      && matches!(&tokens[i + 2], Tok::Ident(id) if id == "for")
      && let Tok::Ident(op_name) = &tokens[i + 3]
      && tokens[i + 4] == Tok::Punct('{')
    {
      ops.push(op_name.clone());
      i += 5;
      continue;
    }
    i += 1;
  }
  ops
}

/// Extracts `fn <name>(...) { ... }` identifier sets from Rust source, keyed by function name.
fn extract_fn_body_idents(src: &str) -> BTreeMap<String, BTreeSet<String>> {
  let tokens = tokenize(src);
  let mut result = BTreeMap::new();
  let mut i = 0usize;
  while i + 2 < tokens.len() {
    if matches!(&tokens[i], Tok::Ident(id) if id == "fn")
      && let Tok::Ident(fn_name) = &tokens[i + 1]
    {
      let mut j = i + 2;
      while j < tokens.len() && tokens[j] != Tok::Punct('{') && tokens[j] != Tok::Punct(';') {
        j += 1;
      }
      if tokens.get(j) == Some(&Tok::Punct('{')) {
        let mut depth = 1usize;
        let mut k = j + 1;
        let mut idents = BTreeSet::new();
        while k < tokens.len() && depth > 0 {
          match &tokens[k] {
            Tok::Punct('{') => depth += 1,
            Tok::Punct('}') => depth -= 1,
            Tok::Ident(id) => {
              idents.insert(id.clone());
            }
            Tok::Punct(_) => {}
          }
          k += 1;
        }
        result.insert(fn_name.clone(), idents);
        i = k;
        continue;
      }
    }
    i += 1;
  }
  result
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
  let entries =
    fs::read_dir(dir).unwrap_or_else(|err| panic!("failed to read {}: {err}", dir.display()));
  for entry in entries {
    let path = entry
      .unwrap_or_else(|err| panic!("failed to read entry in {}: {err}", dir.display()))
      .path();
    if path.is_dir() {
      collect_rs_files(&path, out);
    } else if path.extension().is_some_and(|ext| ext == "rs") {
      out.push(path);
    }
  }
}

#[test]
fn scanner_self_test_ignores_comments_strings_and_blanket_impls() {
  let sample = r###"
    // impl HttpOperation for FakeLineComment { }
    /* outer /* impl HttpOperation for FakeNestedBlock { } */ */
    const RAW: &str = r#"impl HttpOperation for FakeRawString { }"#;
    const STR: &str = "impl HttpOperation for FakeString { \"escaped\" }";
    impl<T: HttpOperation + ?Sized> HttpOperation for &T {}
    impl HttpOperation for RealOpA {}
    impl HttpOperation for RealOpB {}

    fn sample_tier<'a>(x: &'a str) {
      let _brace = '{';
      let _esc = '\'';
      let _s = "FakeInString";
      // FakeInComment
      let _ = (x, RealOpA);
    }
  "###;

  assert_eq!(
    extract_concrete_http_operations(sample),
    vec![String::from("RealOpA"), String::from("RealOpB")]
  );
  let fns = extract_fn_body_idents(sample);
  let body = fns.get("sample_tier").expect("sample_tier extracted");
  assert!(body.contains("RealOpA"));
  assert!(!body.contains("RealOpB"));
  assert!(!body.contains("FakeInString"));
  assert!(!body.contains("FakeInComment"));
}

#[test]
fn every_http_operation_is_classified_and_public_reads_exercised_in_live_wire() {
  let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
  let workspace_root = crate_dir
    .parent()
    .expect("grvtcurl crate lives under workspace root");
  let http_dir = workspace_root
    .join("grvtcurl-proto")
    .join("src")
    .join("http");
  assert!(
    http_dir.is_dir(),
    "expected grvtcurl-proto http directory at {}",
    http_dir.display()
  );

  // 1. Discover every concrete `impl HttpOperation for <Name>` across grvtcurl-proto/src/http.
  let mut http_files = Vec::new();
  collect_rs_files(&http_dir, &mut http_files);
  http_files.sort();
  assert!(!http_files.is_empty(), "no .rs files found in http_dir");

  let mut discovered = BTreeSet::new();
  for path in &http_files {
    let src = fs::read_to_string(path)
      .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    for op in extract_concrete_http_operations(&src) {
      assert!(
        discovered.insert(op.clone()),
        "duplicate HttpOperation impl discovered for `{op}`"
      );
    }
  }
  assert!(
    discovered.len() >= 39,
    "expected at least 39 HttpOperation impls, discovered {}",
    discovered.len()
  );

  // 2. Verify all three lists are duplicate-free, pairwise disjoint, carry non-empty exclusion
  //    reasons, and partition `discovered` exhaustively (zero missing, zero stale).
  let mut public_set = BTreeSet::new();
  for &op in LIVE_PUBLIC_READ_OPS {
    assert!(
      public_set.insert(op.to_owned()),
      "duplicate entry `{op}` in LIVE_PUBLIC_READ_OPS"
    );
  }

  let mut account_set = BTreeSet::new();
  for &op in ACCOUNT_REQUIRED_OPS {
    assert!(
      account_set.insert(op.to_owned()),
      "duplicate entry `{op}` in ACCOUNT_REQUIRED_OPS"
    );
    assert!(
      !public_set.contains(op),
      "`{op}` listed in both LIVE_PUBLIC_READ_OPS and ACCOUNT_REQUIRED_OPS"
    );
  }

  let mut excluded_set = BTreeSet::new();
  for &(op, reason) in EXCLUDED_OPS {
    assert!(
      !reason.trim().is_empty(),
      "excluded operation `{op}` must carry a non-empty reason"
    );
    assert!(
      excluded_set.insert(op.to_owned()),
      "duplicate entry `{op}` in EXCLUDED_OPS"
    );
    assert!(
      !public_set.contains(op),
      "`{op}` listed in both LIVE_PUBLIC_READ_OPS and EXCLUDED_OPS"
    );
    assert!(
      !account_set.contains(op),
      "`{op}` listed in both ACCOUNT_REQUIRED_OPS and EXCLUDED_OPS"
    );
  }

  let mut classified = BTreeSet::new();
  classified.extend(public_set.iter().cloned());
  classified.extend(account_set.iter().cloned());
  classified.extend(excluded_set.iter().cloned());

  let missing: Vec<&String> = discovered.difference(&classified).collect();
  let stale: Vec<&String> = classified.difference(&discovered).collect();
  assert!(
    missing.is_empty() && stale.is_empty(),
    "HttpOperation classification mismatch:\n  missing from lists: {missing:?}\n  stale in lists: {stale:?}"
  );

  // 3. Parse `grvtcurl/tests/live_wire.rs` and assert every public read op and public WS stream is
  //    exercised in Tier 0 function bodies, and no account-required or excluded op is ever called.
  let live_wire_path = crate_dir.join("tests").join("live_wire.rs");
  let live_wire_src = fs::read_to_string(&live_wire_path)
    .unwrap_or_else(|err| panic!("failed to read {}: {err}", live_wire_path.display()));
  let fn_bodies = extract_fn_body_idents(&live_wire_src);

  let mut tier0_rest_idents = BTreeSet::new();
  for helper in [
    "pick_active_perp_instrument",
    "tier0_public_rest_strict_serde",
  ] {
    let body = fn_bodies
      .get(helper)
      .unwrap_or_else(|| panic!("missing expected Tier 0 function `{helper}` in live_wire.rs"));
    tier0_rest_idents.extend(body.iter().cloned());
  }

  let missing_in_tier0: Vec<&str> = LIVE_PUBLIC_READ_OPS
    .iter()
    .copied()
    .filter(|&op| !tier0_rest_idents.contains(op))
    .collect();
  assert!(
    missing_in_tier0.is_empty(),
    "LIVE_PUBLIC_READ_OPS entries not referenced in Tier 0 live_wire.rs bodies: {missing_in_tier0:?}"
  );

  let ws_body = fn_bodies
    .get("tier0_public_ws_subscribe_and_unsubscribe_strict_serde")
    .expect("missing tier0_public_ws_subscribe_and_unsubscribe_strict_serde in live_wire.rs");
  let missing_ws: Vec<&str> = LIVE_PUBLIC_WS_STREAMS
    .iter()
    .copied()
    .filter(|&stream| !ws_body.contains(stream))
    .collect();
  assert!(
    missing_ws.is_empty(),
    "LIVE_PUBLIC_WS_STREAMS entries not referenced in live_wire.rs WS test: {missing_ws:?}"
  );

  let mut all_live_fn_idents = BTreeSet::new();
  for idents in fn_bodies.values() {
    all_live_fn_idents.extend(idents.iter().cloned());
  }
  for &op in ACCOUNT_REQUIRED_OPS {
    assert!(
      !all_live_fn_idents.contains(op),
      "account-required operation `{op}` must not be called in zero-secret tests/live_wire.rs"
    );
  }
  for &(op, _) in EXCLUDED_OPS {
    assert!(
      !all_live_fn_idents.contains(op),
      "excluded operation `{op}` must not be called in tests/live_wire.rs"
    );
  }
}
