//! Moves: what one is, which a position allows, and the position each gives.
//!
//! The legal moves are found in two steps. First every move the pieces could make by the way
//! they move, whatever it does to the mover's own king. Then each is played on a copy of the
//! position and kept if the king is not left attacked. A position is a small value, so a copy
//! costs little, and a pinned piece or a pawn taken in passing needs no rule of its own.

use std::fmt;
use std::ops::Deref;
use std::str::FromStr;

use arrayvec::ArrayVec;

use crate::attacks;
use crate::castling::{self, Wing};
use crate::error::{IllegalMove, ParseMoveError};
use crate::piece::{Color, Piece, Role};
use crate::position::{Position, Setup, can_take_in_passing};
use crate::square::{Rank, Square};

/// What a pawn may become on the last rank.
const PROMOTIONS: [Role; 4] = [Role::Queen, Role::Rook, Role::Bishop, Role::Knight];

/// What a pawn's move says it becomes: one of the four on the last rank, and nothing before it.
const ON_THE_LAST_RANK: [Option<Role>; 4] = [
  Some(Role::Queen),
  Some(Role::Rook),
  Some(Role::Bishop),
  Some(Role::Knight),
];
const BEFORE_IT: [Option<Role>; 1] = [None];

/// A move: the square a piece leaves, the square it goes to, and what a pawn becomes when it
/// reaches the last rank.
///
/// A castle is the king's square and then the square of the rook it castles with, whichever
/// squares the two end on. That is how a Chess960 engine writes one, and no other move goes
/// from a king to its own rook. As text a move is its two squares and the letter of the piece a
/// pawn becomes: `e2e4`, `g1h1`, `a7a8q`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Move {
  pub from: Square,
  pub to: Square,
  pub promotion: Option<Role>,
}

impl fmt::Display for Move {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}{}", self.from, self.to)?;
    match self.promotion {
      Some(role) => write!(f, "{}", role.char()),
      None => Ok(()),
    }
  }
}

/// A move is shown as its text.
impl fmt::Debug for Move {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(self, f)
  }
}

impl FromStr for Move {
  type Err = ParseMoveError;

  /// Reads the text of a move. Whether a position allows the move is for
  /// [`Position::play`] to say.
  fn from_str(text: &str) -> Result<Move, ParseMoveError> {
    let refused = || ParseMoveError(text.to_owned());
    let square = |range| {
      text
        .get(range)
        .and_then(|name: &str| name.parse().ok())
        .ok_or_else(refused)
    };
    let mut rest = text.get(4..).ok_or_else(refused)?.chars();
    let promotion = match (rest.next(), rest.next()) {
      (None, _) => None,
      (Some(letter), None) => Some(
        PROMOTIONS
          .into_iter()
          .find(|role| role.char() == letter)
          .ok_or_else(refused)?,
      ),
      (Some(_), Some(_)) => return Err(refused()),
    };
    Ok(Move {
      from: square(0..2)?,
      to: square(2..4)?,
      promotion,
    })
  }
}

/// The legal moves of a position, in no promised order. It reads as a slice of [`Move`].
#[derive(Clone, PartialEq, Eq, Default)]
pub struct MoveList {
  // No position of a game has more than 218 legal moves, as far as anyone has found. A position
  // is refused when it is read unless a game could have left its pieces on the board, so the
  // moves of any position there is fit with room to spare.
  moves: ArrayVec<Move, 256>,
}

impl Deref for MoveList {
  type Target = [Move];

  fn deref(&self) -> &[Move] {
    &self.moves
  }
}

impl<'a> IntoIterator for &'a MoveList {
  type Item = &'a Move;
  type IntoIter = std::slice::Iter<'a, Move>;

  fn into_iter(self) -> Self::IntoIter {
    self.moves.iter()
  }
}

impl fmt::Debug for MoveList {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_list().entries(self).finish()
  }
}

/// What a move does besides taking a piece from one square to another.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
  /// Nothing: the piece goes to its square, and takes what stands there.
  Plain,
  /// A pawn moves two squares, which may let a pawn beside it take it in passing.
  DoubleStep,
  /// A pawn takes a pawn that stands beside it and not on the square it goes to.
  EnPassant,
  /// The king and a rook both move.
  Castle(Wing),
}

/// A move the pieces could make by the way they move, before it is known whether it leaves the
/// mover's own king attacked.
struct Candidate {
  mv: Move,
  /// The kind of piece that moves.
  role: Role,
  kind: Kind,
}

/// A legal move, with what it is and the position it gives.
#[derive(Clone, Copy)]
pub(crate) struct Legal {
  pub(crate) mv: Move,
  /// The kind of piece that moves.
  pub(crate) role: Role,
  pub(crate) kind: Kind,
  /// The kind of piece it takes, when it takes one.
  pub(crate) captured: Option<Role>,
  /// The position after it.
  pub(crate) after: Position,
}

impl Position {
  /// Every legal move of the side to move.
  pub fn legal_moves(&self) -> MoveList {
    let mut list = MoveList::default();
    self.each_legal(|legal| list.moves.push(legal.mv));
    list
  }

  /// Whether the side to move is in check.
  pub fn is_check(&self) -> bool {
    self
      .placement
      .king(self.turn)
      .is_some_and(|king| self.placement.attacked(king, !self.turn))
  }

  /// Whether the side to move has a move. With none it is mated if it is in check, and
  /// stalemated if it is not.
  pub(crate) fn has_legal_move(&self) -> bool {
    let mut any = false;
    self.each_legal(|_| any = true);
    any
  }

  /// Every legal move with what it is and the position it gives.
  pub(crate) fn legals(&self) -> Vec<Legal> {
    let mut legals = Vec::new();
    self.each_legal(|legal| legals.push(*legal));
    legals
  }

  /// The position a move gives. A move that is not legal here is refused, and this position
  /// is as it was either way.
  pub fn play(&self, mv: Move) -> Result<Position, IllegalMove> {
    let mut played = None;
    self.each_legal(|legal| {
      if legal.mv == mv {
        played = Some(legal.after);
      }
    });
    played.ok_or(IllegalMove(mv))
  }

  /// Hands over each legal move with what it is and the position it gives.
  pub(crate) fn each_legal(&self, mut found: impl FnMut(&Legal)) {
    let us = self.turn;
    self.each_candidate(|candidate| {
      let played = self.carry_out(&candidate);
      let after = &played.after.placement;
      if after
        .king(us)
        .is_some_and(|king| !after.attacked(king, !us))
      {
        found(&played);
      }
    });
  }

  fn each_candidate(&self, mut found: impl FnMut(Candidate)) {
    let us = self.turn;
    let ours = self.placement.color(us);
    let occupied = self.placement.occupied();
    for role in Role::ALL {
      for from in self.placement.of(us, role) {
        let reach = match role {
          Role::Pawn => {
            self.each_pawn_candidate(from, &mut found);
            continue;
          }
          Role::Knight => attacks::knight(from),
          Role::Bishop => attacks::bishop(from, occupied),
          Role::Rook => attacks::rook(from, occupied),
          Role::Queen => attacks::bishop(from, occupied) | attacks::rook(from, occupied),
          Role::King => attacks::king(from),
        };
        for to in reach & !ours {
          found(Candidate {
            mv: Move {
              from,
              to,
              promotion: None,
            },
            role,
            kind: Kind::Plain,
          });
        }
      }
    }
    for wing in Wing::ALL {
      if let Some(mv) = castling::castle(self, wing) {
        found(Candidate {
          mv,
          role: Role::King,
          kind: Kind::Castle(wing),
        });
      }
    }
  }

  fn each_pawn_candidate(&self, from: Square, found: &mut impl FnMut(Candidate)) {
    let us = self.turn;
    let home = match us {
      Color::White => Rank::Second,
      Color::Black => Rank::Seventh,
    };
    let last = (!us).back_rank();
    let occupied = self.placement.occupied();
    // On the last rank a pawn has four moves to a square, one for each piece it may become.
    let mut step = |to: Square, kind: Kind| {
      let promotions: &[Option<Role>] = if to.rank() == last {
        &ON_THE_LAST_RANK
      } else {
        &BEFORE_IT
      };
      for &promotion in promotions {
        found(Candidate {
          mv: Move {
            from,
            to,
            promotion,
          },
          role: Role::Pawn,
          kind,
        });
      }
    };
    if let Some(one) = from.offset(0, us.forward())
      && !occupied.contains(one)
    {
      step(one, Kind::Plain);
      if from.rank() == home
        && let Some(two) = one.offset(0, us.forward())
        && !occupied.contains(two)
      {
        step(two, Kind::DoubleStep);
      }
    }
    let attacked = attacks::pawn(us, from);
    for to in attacked & self.placement.color(!us) {
      step(to, Kind::Plain);
    }
    if let Some(square) = self.en_passant
      && attacked.contains(square)
    {
      step(square, Kind::EnPassant);
    }
  }

  /// A candidate played, whether or not it turns out to be legal.
  fn carry_out(&self, candidate: &Candidate) -> Legal {
    let Candidate { mv, role, kind } = *candidate;
    let (us, them) = (self.turn, !self.turn);
    let rank = us.back_rank();
    let piece = |role| Piece { color: us, role };
    let lifted = self.placement.without(mv.from);
    let placement = match kind {
      Kind::Plain | Kind::DoubleStep => lifted
        .without(mv.to)
        .with(mv.to, piece(mv.promotion.unwrap_or(role))),
      // The pawn taken stands on the file its taker goes to and the rank its taker leaves.
      Kind::EnPassant => lifted
        .without(Square::new(mv.to.file(), mv.from.rank()))
        .with(mv.to, piece(role)),
      // The move names the rook's square. Both pieces land where castling on that wing puts
      // them, wherever they started.
      Kind::Castle(wing) => lifted
        .without(mv.to)
        .with(Square::new(wing.king_file(), rank), piece(Role::King))
        .with(Square::new(wing.rook_file(), rank), piece(Role::Rook)),
    };
    let captured = match kind {
      Kind::Plain | Kind::DoubleStep => self.placement.piece_at(mv.to).map(|taken| taken.role),
      Kind::EnPassant => Some(Role::Pawn),
      Kind::Castle(_) => None,
    };
    // A right goes when its king moves, and when anything leaves or lands on its rook's
    // square: the rook has moved away or has been taken there. It never comes back.
    let castling = self.castling.keep(|color, file| {
      let rook = Square::new(file, color.back_rank());
      !(color == us && role == Role::King) && rook != mv.from && rook != mv.to
    });
    let en_passant = match kind {
      Kind::DoubleStep => mv
        .from
        .offset(0, us.forward())
        .filter(|passed| can_take_in_passing(&placement, them, *passed)),
      Kind::Plain | Kind::EnPassant | Kind::Castle(_) => None,
    };
    let after = Position::assemble(Setup {
      placement,
      turn: them,
      castling,
      en_passant,
      halfmove_clock: if role == Role::Pawn || captured.is_some() {
        0
      } else {
        self.halfmove_clock.saturating_add(1)
      },
      fullmove_number: match us {
        Color::White => self.fullmove_number,
        Color::Black => self.fullmove_number.saturating_add(1),
      },
    });
    Legal {
      mv,
      role,
      kind,
      captured,
      after,
    }
  }
}

#[cfg(test)]
mod cozy_tests;
#[cfg(test)]
mod tests;
