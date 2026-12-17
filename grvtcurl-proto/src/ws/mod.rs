//! Transport-blind GRVT WebSocket JSON-RPC 2.0 session state machine and L2 order book
//! synchronization.

/// Deterministic L2 order book synchronization for GRVT `v1.book.s` / `v1.book.d` feeds.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod book;
/// Sans-I/O JSON-RPC 2.0 WebSocket session state machine (heartbeat, replay, sequence gaps, Trade
/// WS RPCs).
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod session;

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use book::{BookApplyOutcome, L2BookState};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use session::{StreamSubscription, WsEvent, WsOutbound, WsSession, WsSessionConfig};
pub use tidecurl_utils::{HeartbeatAction, HeartbeatConfig, HeartbeatTracker};
