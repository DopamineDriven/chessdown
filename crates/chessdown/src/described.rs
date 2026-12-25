//! A legal move told in full: how it is written, what moves, what it takes, and where it
//! leaves the game.
//!
//! A [`Move`] is two squares. That is enough to play one and not enough to show one: a board
//! that draws a castle has to move a rook as well, and one that draws a pawn taking in passing
//! has to clear a square the pawn never went to.

use crate::castling::Wing;
use crate::error::IllegalMove;
use crate::moves::{Kind, Legal, Move};
use crate::piece::Role;
use crate::position::Position;
use crate::san;
use crate::square::Square;

/// What a move does besides taking a piece from one square to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoveKind {
  /// Nothing more: the piece goes to its square and takes what stands there.
  Normal,
  /// A pawn takes the pawn that has just passed it. The pawn taken stands on `pawn`, and not
  /// on the square its taker goes to.
  EnPassant { pawn: Square },
  /// The king and a rook both move. The move itself names the king's square and then the
  /// rook's, so `rook_from` is where the move goes to. The king lands on `king_to` and the
  /// rook on `rook_to`. Either may be the square it already stands on.
  Castle {
    wing: Wing,
    king_to: Square,
    rook_from: Square,
    rook_to: Square,
  },
}

/// A legal move with all there is to say about it in the position it is played in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Described {
  pub mv: Move,
  /// The move as a person writes it: `Nf3`, `O-O`, `exd5#`.
  pub san: String,
  /// The kind of piece that moves. For a castle that is the king.
  pub role: Role,
  /// The kind of piece it takes, when it takes one.
  pub captured: Option<Role>,
  pub kind: MoveKind,
  /// The position after it.
  pub after: Position,
}

impl Described {
  /// One of a position's legal moves, given all of them.
  fn new(legals: &[Legal], legal: &Legal) -> Described {
    let Move { from, to, .. } = legal.mv;
    Described {
      mv: legal.mv,
      san: san::write(legals, legal),
      role: legal.role,
      captured: legal.captured,
      kind: match legal.kind {
        Kind::Plain | Kind::DoubleStep => MoveKind::Normal,
        // The pawn taken stands on the file its taker goes to and the rank its taker leaves.
        Kind::EnPassant => MoveKind::EnPassant {
          pawn: Square::new(to.file(), from.rank()),
        },
        Kind::Castle(wing) => MoveKind::Castle {
          wing,
          king_to: Square::new(wing.king_file(), from.rank()),
          rook_from: to,
          rook_to: Square::new(wing.rook_file(), from.rank()),
        },
      },
      after: legal.after,
    }
  }
}

impl Position {
  /// Every legal move of the side to move, each told in full, in the order
  /// [`Position::legal_moves`] lists them.
  pub fn described_moves(&self) -> Vec<Described> {
    let legals = self.legals();
    legals
      .iter()
      .map(|legal| Described::new(&legals, legal))
      .collect()
  }

  /// A line of moves from this position, each told in full in the position the one before it
  /// gave. A move that cannot be played ends the line, and what was told before it stands.
  pub fn described_line(&self, moves: &[Move]) -> Vec<Described> {
    moves
      .iter()
      .scan(*self, |position, mv| {
        let told = position.describe(*mv).ok()?;
        *position = told.after;
        Some(told)
      })
      .collect()
  }

  /// One legal move told in full.
  pub fn describe(&self, mv: Move) -> Result<Described, IllegalMove> {
    let legals = self.legals();
    legals
      .iter()
      .find(|legal| legal.mv == mv)
      .map(|legal| Described::new(&legals, legal))
      .ok_or(IllegalMove(mv))
  }
}

#[cfg(test)]
mod tests;
