//! The 960 starting positions, each by its number.
//!
//! Reinhard Scharnagl's table numbers them from 0 to 959. A number is read as four choices, one
//! after another: the file of the bishop on light squares, the file of the bishop on dark
//! squares, which of the six squares then free the queen takes, and which two of the five
//! squares then free the knights take. A rook, the king and a rook fill the three that are left,
//! in that order, which is what puts the king between its rooks.

use std::fmt;

use arrayvec::ArrayVec;

use crate::castling::{CastlingRights, Wing};
use crate::error::InvalidScharnaglId;
use crate::piece::{Color, Piece, Role};
use crate::position::{Placement, Position, Setup};
use crate::square::{File, Rank, Square};

/// The two of five free squares the knights take, for each of the ten ways to choose them, in
/// the table's order.
const KNIGHTS: [(usize, usize); 10] = [
  (0, 1),
  (0, 2),
  (0, 3),
  (0, 4),
  (1, 2),
  (1, 3),
  (1, 4),
  (2, 3),
  (2, 4),
  (3, 4),
];

/// The number of a Chess960 starting position, from 0 to 959.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScharnaglId(u16);

impl ScharnaglId {
  /// How many starting positions there are.
  pub const COUNT: u16 = 960;

  /// The start of ordinary chess.
  pub const STANDARD: ScharnaglId = ScharnaglId(518);

  pub const fn get(self) -> u16 {
    self.0
  }

  /// The number of the start a position is, when it is one: the pieces of a start, White to
  /// move, every right to castle, and no move yet played.
  pub fn of(position: &Position) -> Option<ScharnaglId> {
    let rank = File::ALL
      .into_iter()
      .map(|file| {
        position
          .piece_at(Square::new(file, Rank::First))
          .filter(|piece| piece.color == Color::White)
          .map(|piece| piece.role)
      })
      .collect::<Option<ArrayVec<Role, 8>>>()?;
    // White's back rank gives the only number it could be. Whether the rest of the position is
    // that start is settled by setting the start up and comparing.
    let id = number_of(rank)?;
    (Position::start(id) == *position).then_some(id)
  }
}

impl TryFrom<u16> for ScharnaglId {
  type Error = InvalidScharnaglId;

  fn try_from(number: u16) -> Result<ScharnaglId, InvalidScharnaglId> {
    if number < ScharnaglId::COUNT {
      Ok(ScharnaglId(number))
    } else {
      Err(InvalidScharnaglId(number))
    }
  }
}

impl From<ScharnaglId> for u16 {
  fn from(id: ScharnaglId) -> u16 {
    id.0
  }
}

impl fmt::Display for ScharnaglId {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}", self.0)
  }
}

/// The pieces of a start's back rank, from the a-file to the h-file.
///
/// The rank is built backwards from the way the number is read. It begins as the rook, king and
/// rook that come last, and each earlier choice is slid in where the number puts it among the
/// squares that were free at its turn. The bishops go in last, by file.
fn back_rank(id: ScharnaglId) -> ArrayVec<Role, 8> {
  let number = usize::from(id.0);
  let (number, light) = (number / 4, number % 4);
  let (number, dark) = (number / 4, number % 4);
  let (knights, queen) = (number / 6, number % 6);
  let (first, second) = KNIGHTS[knights];
  // Files count from 0 at the a-file. a1 is a dark square, so the dark ones are even.
  let (dark, light) = (2 * dark, 2 * light + 1);

  let mut rank = ArrayVec::new();
  rank.extend([Role::Rook, Role::King, Role::Rook]);
  rank.insert(first, Role::Knight);
  rank.insert(second, Role::Knight);
  rank.insert(queen, Role::Queen);
  rank.insert(dark.min(light), Role::Bishop);
  rank.insert(dark.max(light), Role::Bishop);
  rank
}

/// The number whose back rank this is. The pieces are lifted out in the reverse of the order
/// `back_rank` slides them in, and where each one stood is its part of the number. A rank that
/// is no start's may still give a number, so the caller compares what the number gives.
fn number_of(mut rank: ArrayVec<Role, 8>) -> Option<ScharnaglId> {
  let mut lift = |role: Role| {
    let index = rank.iter().rposition(|standing| *standing == role)?;
    rank.remove(index);
    Some(index)
  };
  let (high, low) = (lift(Role::Bishop)?, lift(Role::Bishop)?);
  let (dark, light) = match (low % 2, high % 2) {
    (0, 1) => (low, high),
    (1, 0) => (high, low),
    _ => return None,
  };
  let queen = lift(Role::Queen)?;
  let (second, first) = (lift(Role::Knight)?, lift(Role::Knight)?);
  let knights = KNIGHTS.iter().position(|pair| *pair == (first, second))?;
  let number = ((knights * 6 + queen) * 4 + dark / 2) * 4 + light / 2;
  ScharnaglId::try_from(u16::try_from(number).ok()?).ok()
}

impl Position {
  /// The starting position with this number: White to move, both sides with both rights to
  /// castle, and Black's pieces facing White's file for file.
  pub fn start(id: ScharnaglId) -> Position {
    let rank = back_rank(id);
    let placement = File::ALL.into_iter().zip(rank.iter().copied()).fold(
      Placement::EMPTY,
      |placement, (file, role)| {
        Color::ALL.into_iter().fold(placement, |placement, color| {
          let pawns = match color {
            Color::White => Rank::Second,
            Color::Black => Rank::Seventh,
          };
          let pawn = Piece {
            color,
            role: Role::Pawn,
          };
          placement
            .with(Square::new(file, color.back_rank()), Piece { color, role })
            .with(Square::new(file, pawns), pawn)
        })
      },
    );
    // The king stands between its rooks, so the first rook along the rank is the queen's wing.
    let mut rooks = File::ALL
      .into_iter()
      .zip(rank)
      .filter(|(_, role)| *role == Role::Rook)
      .map(|(file, _)| file);
    let castling =
      rooks
        .next()
        .zip(rooks.next())
        .map_or(CastlingRights::NONE, |(queen_side, king_side)| {
          Color::ALL
            .into_iter()
            .fold(CastlingRights::NONE, |rights, color| {
              rights
                .with(color, Wing::Queen, queen_side)
                .with(color, Wing::King, king_side)
            })
        });
    Position::assemble(Setup {
      placement,
      turn: Color::White,
      castling,
      en_passant: None,
      halfmove_clock: 0,
      fullmove_number: 1,
    })
  }
}

#[cfg(test)]
mod tests;
