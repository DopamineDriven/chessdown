//! What the tests of several modules share: squares and sets of squares written by name.

use crate::bitboard::Bitboard;
use crate::square::Square;

/// The square a name stands for. A test that misspells one fails with the name.
pub(crate) fn at(name: &str) -> Square {
  name.parse().expect(name)
}

pub(crate) fn squares<const N: usize>(names: [&str; N]) -> [Square; N] {
  names.map(at)
}

pub(crate) fn set<const N: usize>(names: [&str; N]) -> Bitboard {
  squares(names)
    .into_iter()
    .fold(Bitboard::EMPTY, Bitboard::with)
}
