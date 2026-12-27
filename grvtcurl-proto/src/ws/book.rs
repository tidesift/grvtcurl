//! Deterministic GRVT L2 order book state built on `tidecurl_utils::L2Book` with snapshot (`seq =
//! 0`) and contiguous `prev_sequence_number == last_seq` delta synchronization.

use std::vec::Vec;

use grvtcurl_types::{
  Decimal, InstrumentName, SequenceNumber,
  rest::market::OrderBook,
  ws::{WsFeedEvent, WsPushMessage},
};
use tidecurl_utils::L2Book;
use vitrina::View;

/// Outcome of applying an order book snapshot or delta onto [`L2BookState`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, is(attrs(inline)))]
pub enum BookApplyOutcome {
  /// Full snapshot (`v1.book.s`, REST `/full/v1/book`, or `sequence_number == 0`) replaced the
  /// local book.
  AppliedSnapshot,
  /// Incremental delta (`v1.book.d`) chained contiguously and updated the local book.
  AppliedDelta,
  /// Sequence discontinuity detected; local book was cleared and caller must re-snapshot.
  SequenceGap {
    /// Expected predecessor sequence number.
    expected_prev: SequenceNumber,
    /// Received `prev_sequence_number` (or `sequence_number` when `prev_sequence_number` was
    /// omitted).
    received: SequenceNumber,
  },
  /// No snapshot has been applied yet; delta ignored until a snapshot arrives.
  AwaitingSnapshot,
  /// Push message belonged to a non-book stream or a different instrument.
  IgnoredOther,
}

/// Deterministic local L2 order book state for a single GRVT instrument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct L2BookState {
  instrument: InstrumentName,
  book: L2Book<Decimal, Decimal>,
  last_sequence: Option<SequenceNumber>,
}

impl L2BookState {
  /// Creates an unsynchronized [`L2BookState`] for `instrument`.
  #[inline]
  pub const fn new(instrument: InstrumentName) -> Self {
    Self {
      instrument,
      book: L2Book::new(),
      last_sequence: None,
    }
  }

  /// Returns the instrument tracked by this book.
  #[inline]
  pub const fn instrument(&self) -> &InstrumentName {
    &self.instrument
  }

  /// Returns a shared reference to the underlying [`L2Book`].
  #[inline]
  pub const fn book(&self) -> &L2Book<Decimal, Decimal> {
    &self.book
  }

  /// Returns the last applied [`SequenceNumber`], or `None` before initialization or after a
  /// sequence-gap reset.
  #[inline]
  pub const fn last_sequence(&self) -> Option<SequenceNumber> {
    self.last_sequence
  }

  /// Returns `true` when the book holds an initialized snapshot with no unrecovered gap.
  #[inline]
  pub const fn is_synced(&self) -> bool {
    self.last_sequence.is_some()
  }

  /// Clears all levels and resets synchronization state.
  #[inline]
  pub fn reset(&mut self) {
    self.book.clear();
    self.last_sequence = None;
  }

  /// Replaces the local book with a full snapshot (`POST /full/v1/book` or `v1.book.s`).
  pub fn apply_snapshot(&mut self, snapshot: &OrderBook, sequence: SequenceNumber) {
    if snapshot.instrument() != &self.instrument {
      return;
    }
    self.book.replace_snapshot(
      snapshot.bids().iter().map(|lvl| (lvl.price(), lvl.size())),
      snapshot.asks().iter().map(|lvl| (lvl.price(), lvl.size())),
      |size| size.is_positive(),
    );
    self.last_sequence = Some(sequence);
  }

  /// Applies an incremental `v1.book.d` delta carrying `sequence` and optional `prev_sequence`.
  pub fn apply_delta(
    &mut self,
    delta: &OrderBook,
    sequence: SequenceNumber,
    prev_sequence: Option<SequenceNumber>,
  ) -> BookApplyOutcome {
    if delta.instrument() != &self.instrument {
      return BookApplyOutcome::IgnoredOther;
    }
    if sequence.is_snapshot() {
      self.apply_snapshot(delta, sequence);
      return BookApplyOutcome::AppliedSnapshot;
    }

    let Some(last) = self.last_sequence else {
      return BookApplyOutcome::AwaitingSnapshot;
    };

    if !last.is_snapshot() {
      let contiguous = match prev_sequence {
        Some(prev) => prev.get() == last.get(),
        None => last
          .checked_next()
          .is_some_and(|next| next.get() == sequence.get()),
      };
      if !contiguous {
        self.reset();
        return BookApplyOutcome::SequenceGap {
          expected_prev: last,
          received: prev_sequence.unwrap_or(sequence),
        };
      }
    }

    self.book.apply_deltas(
      delta.bids().iter().map(|lvl| (lvl.price(), lvl.size())),
      delta.asks().iter().map(|lvl| (lvl.price(), lvl.size())),
      |size| size.is_positive(),
    );
    self.last_sequence = Some(sequence);
    BookApplyOutcome::AppliedDelta
  }

  /// Applies a typed GRVT [`WsPushMessage`] if it carries `BookSnapshot` or `BookDelta` for this
  /// instrument.
  pub fn apply_push(&mut self, msg: &WsPushMessage) -> BookApplyOutcome {
    match msg.event() {
      WsFeedEvent::BookSnapshot(snapshot) if snapshot.instrument() == &self.instrument => {
        self.apply_snapshot(snapshot, msg.sequence_number());
        BookApplyOutcome::AppliedSnapshot
      }
      WsFeedEvent::BookDelta(delta) if delta.instrument() == &self.instrument => {
        self.apply_delta(delta, msg.sequence_number(), msg.prev_sequence_number())
      }
      _ => BookApplyOutcome::IgnoredOther,
    }
  }

  /// Returns the best bid `(price, size)`, if any.
  #[inline]
  pub fn best_bid(&self) -> Option<(Decimal, Decimal)> {
    self.book.best_bid().map(|(&p, &s)| (p, s))
  }

  /// Returns the best ask `(price, size)`, if any.
  #[inline]
  pub fn best_ask(&self) -> Option<(Decimal, Decimal)> {
    self.book.best_ask().map(|(&p, &s)| (p, s))
  }

  /// Returns the arithmetic midpoint `(best_bid + best_ask) / 2` when both sides are populated.
  pub fn mid_price(&self) -> Option<Decimal> {
    let (bid, _) = self.best_bid()?;
    let (ask, _) = self.best_ask()?;
    bid.checked_add(ask)?.checked_div(Decimal::from(2_u32))
  }

  /// Returns the inside spread `best_ask - best_bid` when both sides are populated.
  pub fn spread(&self) -> Option<Decimal> {
    let (bid, _) = self.best_bid()?;
    let (ask, _) = self.best_ask()?;
    ask.checked_sub(bid)
  }

  /// Returns up to `depth` bid levels ordered highest price first.
  #[inline]
  pub fn top_bids(&self, depth: usize) -> Vec<(Decimal, Decimal)> {
    self.book.top_bids(depth)
  }

  /// Returns up to `depth` ask levels ordered lowest price first.
  #[inline]
  pub fn top_asks(&self, depth: usize) -> Vec<(Decimal, Decimal)> {
    self.book.top_asks(depth)
  }
}
