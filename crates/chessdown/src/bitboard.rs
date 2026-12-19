//! A set of squares, one bit for each.
//!
//! Bit 0 is a1 and bit 63 is h8, counting along each rank from the a-file. Iterating a set gives
//! its squares in that order.

use std::fmt;
use std::ops::{BitAnd, BitOr, Not};

use crate::square::{Rank, Square};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Bitboard(u64);

impl Bitboard {
  pub(crate) const EMPTY: Bitboard = Bitboard(0);

  /// The one square.
  pub(crate) fn of(square: Square) -> Bitboard {
    Bitboard(1 << square.index())
  }

  /// The eight squares of a rank.
  pub(crate) fn rank(rank: Rank) -> Bitboard {
    Bitboard(0xff << (8 * rank.index()))
  }

  pub(crate) fn with(self, square: Square) -> Bitboard {
    self | Bitboard::of(square)
  }

  pub(crate) fn without(self, square: Square) -> Bitboard {
    Bitboard(self.0 & !Bitboard::of(square).0)
  }

  pub(crate) fn contains(self, square: Square) -> bool {
    !(self & Bitboard::of(square)).is_empty()
  }

  pub(crate) fn is_empty(self) -> bool {
    self.0 == 0
  }

  pub(crate) fn count(self) -> u32 {
    self.0.count_ones()
  }

  /// The square nearest a1.
  pub(crate) fn first(self) -> Option<Square> {
    // An empty set has 64 trailing zeros, which is no square.
    Square::from_index(self.0.trailing_zeros())
  }

  /// The square nearest h8.
  pub(crate) fn last(self) -> Option<Square> {
    // An empty set has 64 leading zeros, and 63 less 64 is no number.
    63_u32
      .checked_sub(self.0.leading_zeros())
      .and_then(Square::from_index)
  }
}

impl BitOr for Bitboard {
  type Output = Bitboard;

  fn bitor(self, other: Bitboard) -> Bitboard {
    Bitboard(self.0 | other.0)
  }
}

impl BitAnd for Bitboard {
  type Output = Bitboard;

  fn bitand(self, other: Bitboard) -> Bitboard {
    Bitboard(self.0 & other.0)
  }
}

/// Every square that is not in the set.
impl Not for Bitboard {
  type Output = Bitboard;

  fn not(self) -> Bitboard {
    Bitboard(!self.0)
  }
}

impl Iterator for Bitboard {
  type Item = Square;

  fn next(&mut self) -> Option<Square> {
    let square = self.first()?;
    *self = self.without(square);
    Some(square)
  }
}

/// A set is shown as the squares in it: `{a1, e4}`.
impl fmt::Debug for Bitboard {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_set().entries(*self).finish()
  }
}

#[cfg(test)]
mod tests;
