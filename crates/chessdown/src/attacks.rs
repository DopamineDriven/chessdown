//! The squares a piece attacks from where it stands.
//!
//! Each is worked out by stepping across the board, with no tables. A knight, a king and a pawn
//! take one step each way. A bishop and a rook keep stepping until the edge or the first piece,
//! and that piece's square counts as attacked: whether it can be taken is for the caller, who
//! knows whose it is.

use crate::bitboard::Bitboard;
use crate::piece::Color;
use crate::square::Square;

/// A step as files toward the h-file and ranks toward the eighth.
type Step = (i8, i8);

const KNIGHT: [Step; 8] = [
  (1, 2),
  (2, 1),
  (2, -1),
  (1, -2),
  (-1, -2),
  (-2, -1),
  (-2, 1),
  (-1, 2),
];

const KING: [Step; 8] = [
  (0, 1),
  (1, 1),
  (1, 0),
  (1, -1),
  (0, -1),
  (-1, -1),
  (-1, 0),
  (-1, 1),
];

const DIAGONALS: [Step; 4] = [(1, 1), (1, -1), (-1, -1), (-1, 1)];

const LINES: [Step; 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];

/// The squares one step away, for each step that stays on the board.
fn steps(from: Square, steps: &[Step]) -> Bitboard {
  steps
    .iter()
    .filter_map(|&(files, ranks)| from.offset(files, ranks))
    .fold(Bitboard::EMPTY, Bitboard::with)
}

/// The squares along each direction, up to and including the first that is occupied.
fn rays(from: Square, occupied: Bitboard, directions: &[Step]) -> Bitboard {
  let mut seen = Bitboard::EMPTY;
  for &(files, ranks) in directions {
    let mut square = from;
    while let Some(next) = square.offset(files, ranks) {
      seen = seen.with(next);
      if occupied.contains(next) {
        break;
      }
      square = next;
    }
  }
  seen
}

pub(crate) fn knight(from: Square) -> Bitboard {
  steps(from, &KNIGHT)
}

pub(crate) fn king(from: Square) -> Bitboard {
  steps(from, &KING)
}

/// The two squares a pawn of this color attacks. They are not the squares it moves to.
pub(crate) fn pawn(color: Color, from: Square) -> Bitboard {
  steps(from, &[(-1, color.forward()), (1, color.forward())])
}

pub(crate) fn bishop(from: Square, occupied: Bitboard) -> Bitboard {
  rays(from, occupied, &DIAGONALS)
}

pub(crate) fn rook(from: Square, occupied: Bitboard) -> Bitboard {
  rays(from, occupied, &LINES)
}

#[cfg(test)]
mod tests;
