//! A position: where the pieces stand, whose move it is, and what the moves so far left behind.

use std::fmt;

use crate::attacks;
use crate::bitboard::Bitboard;
use crate::castling::{CastlingRights, Wing};
use crate::error::PositionError;
use crate::piece::{Color, Piece, Role};
use crate::square::{File, Rank, Square};

/// How many of each kind of piece a pawn can become a side starts with.
const STARTS_WITH: [(Role, u32); 4] = [
  (Role::Queen, 1),
  (Role::Rook, 2),
  (Role::Bishop, 2),
  (Role::Knight, 2),
];

/// Where the pieces stand: a set of squares for each color and one for each kind of piece.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Placement {
  colors: [Bitboard; 2],
  roles: [Bitboard; 6],
}

impl Placement {
  pub(crate) const EMPTY: Placement = Placement {
    colors: [Bitboard::EMPTY; 2],
    roles: [Bitboard::EMPTY; 6],
  };

  /// The squares that hold a piece of this color.
  pub(crate) fn color(&self, color: Color) -> Bitboard {
    self.colors[usize::from(color.index())]
  }

  fn role(&self, role: Role) -> Bitboard {
    self.roles[usize::from(role.index())]
  }

  /// The squares that hold a piece.
  pub(crate) fn occupied(&self) -> Bitboard {
    self.color(Color::White) | self.color(Color::Black)
  }

  /// The squares that hold this kind of piece of this color.
  pub(crate) fn of(&self, color: Color, role: Role) -> Bitboard {
    self.color(color) & self.role(role)
  }

  /// Where this color's king stands.
  pub(crate) fn king(&self, color: Color) -> Option<Square> {
    self.of(color, Role::King).first()
  }

  pub(crate) fn piece_at(&self, square: Square) -> Option<Piece> {
    let color = Color::ALL
      .into_iter()
      .find(|color| self.color(*color).contains(square))?;
    let role = Role::ALL
      .into_iter()
      .find(|role| self.role(*role).contains(square))?;
    Some(Piece { color, role })
  }

  /// The same pieces with this one on a square that was empty.
  pub(crate) fn with(mut self, square: Square, piece: Piece) -> Placement {
    let color = &mut self.colors[usize::from(piece.color.index())];
    *color = color.with(square);
    let role = &mut self.roles[usize::from(piece.role.index())];
    *role = role.with(square);
    self
  }

  /// The same pieces with a square emptied.
  pub(crate) fn without(mut self, square: Square) -> Placement {
    self.colors = self.colors.map(|color| color.without(square));
    self.roles = self.roles.map(|role| role.without(square));
    self
  }

  /// Whether a piece of this color attacks a square.
  pub(crate) fn attacked(&self, square: Square, by: Color) -> bool {
    // Each kind of piece is looked for where a piece of that kind standing on the square would
    // itself attack. For a pawn that is the other color's pawn, since pawns attack forward.
    let occupied = self.occupied();
    let queens = self.role(Role::Queen);
    let attackers = (attacks::knight(square) & self.role(Role::Knight))
      | (attacks::king(square) & self.role(Role::King))
      | (attacks::pawn(!by, square) & self.role(Role::Pawn))
      | (attacks::bishop(square, occupied) & (self.role(Role::Bishop) | queens))
      | (attacks::rook(square, occupied) & (self.role(Role::Rook) | queens));
    !(attackers & self.color(by)).is_empty()
  }
}

/// The parts of a position, before they have been checked against each other.
pub(crate) struct Setup {
  pub(crate) placement: Placement,
  pub(crate) turn: Color,
  pub(crate) castling: CastlingRights,
  pub(crate) en_passant: Option<Square>,
  pub(crate) halfmove_clock: u16,
  pub(crate) fullmove_number: u16,
}

/// One position of a game. It is a small value: playing a move gives another and leaves this
/// one as it was.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Position {
  pub(crate) placement: Placement,
  pub(crate) turn: Color,
  pub(crate) castling: CastlingRights,
  pub(crate) en_passant: Option<Square>,
  pub(crate) halfmove_clock: u16,
  pub(crate) fullmove_number: u16,
}

impl Position {
  /// The position these parts make, when they can make one.
  pub(crate) fn new(setup: Setup) -> Result<Position, PositionError> {
    let Setup {
      placement,
      turn,
      castling,
      en_passant,
      halfmove_clock,
      fullmove_number,
    } = setup;
    for color in Color::ALL {
      let kings = placement.of(color, Role::King).count();
      if kings != 1 {
        return Err(PositionError::Kings {
          color,
          count: kings,
        });
      }
      // A game only takes pieces away, and turns a pawn into a piece. So a side has at most its
      // eight pawns, and each piece beyond those it started with is a pawn that is gone. That
      // also keeps a position's legal moves to a number a move list can hold.
      let pawns = placement.of(color, Role::Pawn).count();
      if pawns > 8 {
        return Err(PositionError::TooManyPawns {
          color,
          count: pawns,
        });
      }
      let promoted: u32 = STARTS_WITH
        .into_iter()
        .map(|(role, count)| placement.of(color, role).count().saturating_sub(count))
        .sum();
      if promoted > 8 - pawns {
        return Err(PositionError::TooManyPromoted {
          color,
          count: promoted,
        });
      }
    }
    let back_ranks = Bitboard::rank(Rank::First) | Bitboard::rank(Rank::Eighth);
    if let Some(square) = (placement.role(Role::Pawn) & back_ranks).first() {
      return Err(PositionError::PawnOnBackRank(square));
    }
    for color in Color::ALL {
      for wing in Wing::ALL {
        if let Some(file) = castling.rook_file(color, wing)
          && !can_hold(&placement, color, wing, file)
        {
          return Err(PositionError::Castling { color, wing, file });
        }
      }
    }
    if let Some(square) = en_passant
      && !passed_over(&placement, turn, square)
    {
      return Err(PositionError::EnPassant(square));
    }
    // The side that just moved cannot have left its own king to be taken.
    if let Some(king) = placement.king(!turn)
      && placement.attacked(king, turn)
    {
      return Err(PositionError::OpponentInCheck(!turn));
    }
    // The square is kept only when a pawn can take there. Then two positions that allow the
    // same moves have the same en passant square, and one that allows none has none.
    let en_passant = en_passant.filter(|square| can_take_in_passing(&placement, turn, *square));
    Ok(Position::assemble(Setup {
      placement,
      turn,
      castling,
      en_passant,
      halfmove_clock,
      fullmove_number,
    }))
  }

  /// The position these parts make, for parts that are known to make one, such as a start.
  /// Nothing is checked.
  pub(crate) fn assemble(setup: Setup) -> Position {
    Position {
      placement: setup.placement,
      turn: setup.turn,
      castling: setup.castling,
      en_passant: setup.en_passant,
      halfmove_clock: setup.halfmove_clock,
      fullmove_number: setup.fullmove_number,
    }
  }

  /// The piece on a square, if one stands there.
  pub fn piece_at(&self, square: Square) -> Option<Piece> {
    self.placement.piece_at(square)
  }

  /// The side whose move it is.
  pub fn turn(&self) -> Color {
    self.turn
  }

  /// The rights to castle that are left.
  pub fn castling(&self) -> CastlingRights {
    self.castling
  }

  /// The square a pawn has just passed over by moving two, when a pawn can take it there.
  pub fn en_passant(&self) -> Option<Square> {
    self.en_passant
  }

  /// How many moves each side's last was, counted singly, since a pawn moved or a piece was
  /// taken.
  pub fn halfmove_clock(&self) -> u16 {
    self.halfmove_clock
  }

  /// The number of the move about to be played, which starts at 1 and goes up after Black's.
  pub fn fullmove_number(&self) -> u16 {
    self.fullmove_number
  }

  /// Whether this is the position another is, as the rule on repeating a position counts it:
  /// the same pieces on the same squares, the same side to move, and the same moves to be
  /// had, which the rights to castle and the pawn that can be taken in passing decide. The two
  /// counters are no part of it.
  pub fn same_position(&self, other: &Position) -> bool {
    self.placement == other.placement
      && self.turn == other.turn
      && self.castling == other.castling
      && self.en_passant == other.en_passant
  }

  /// Whether neither side could mate even with the other's help, so that the game is drawn:
  /// the kings alone, with one knight, or with any number of bishops that all stand on squares
  /// of one color.
  pub fn is_insufficient_material(&self) -> bool {
    let all = |role| self.placement.role(role);
    if !(all(Role::Pawn) | all(Role::Rook) | all(Role::Queen)).is_empty() {
      return false;
    }
    let knights = all(Role::Knight).count();
    // The color of a square is whether its file and rank, counted from zero, add up to an even
    // number.
    let mut bishops = all(Role::Bishop)
      .into_iter()
      .map(|square| (square.file().index() + square.rank().index()) % 2);
    match bishops.next() {
      // Two knights can mate a king that walks into the corner for them. One cannot.
      None => knights <= 1,
      Some(first) => knights == 0 && bishops.all(|color| color == first),
    }
  }
}

/// Whether a side can hold the right to castle on a wing with a rook on this file: its king is
/// on its back rank, and its own rook stands there on that file, on that side of the king.
fn can_hold(placement: &Placement, color: Color, wing: Wing, file: File) -> bool {
  let rank = color.back_rank();
  let rook = Piece {
    color,
    role: Role::Rook,
  };
  placement.piece_at(Square::new(file, rank)) == Some(rook)
    && placement.king(color).is_some_and(|king| {
      king.rank() == rank
        && match wing {
          Wing::King => file > king.file(),
          Wing::Queen => file < king.file(),
        }
    })
}

/// Whether a pawn of the side that just moved can have passed over this square by moving two:
/// it stands just beyond the square, and the square and the one it came from are empty.
fn passed_over(placement: &Placement, turn: Color, square: Square) -> bool {
  // Seen from the square, the pawn now stands toward the side to move, and it came from the
  // other way.
  let (rank, toward_mover) = match turn {
    Color::White => (Rank::Sixth, -1),
    Color::Black => (Rank::Third, 1),
  };
  let pawn = Piece {
    color: !turn,
    role: Role::Pawn,
  };
  let stands = square.offset(0, toward_mover);
  let came_from = square.offset(0, -toward_mover);
  square.rank() == rank
    && placement.piece_at(square).is_none()
    && stands.is_some_and(|stands| placement.piece_at(stands) == Some(pawn))
    && came_from.is_some_and(|came_from| placement.piece_at(came_from).is_none())
}

/// Whether a pawn of the side to move can legally take the pawn that has just passed over this
/// square. Each pawn beside it is tried: the capture is made on a copy of the board, where it
/// lifts both pawns off their rank, and it stands if the mover's king is then not attacked.
pub(crate) fn can_take_in_passing(placement: &Placement, turn: Color, square: Square) -> bool {
  let taker = Piece {
    color: turn,
    role: Role::Pawn,
  };
  let Some(taken) = square.offset(0, -turn.forward()) else {
    return false;
  };
  // A pawn of the other color on the square would attack exactly the squares a taker stands on.
  let takers = attacks::pawn(!turn, square) & placement.of(turn, Role::Pawn);
  takers.into_iter().any(|from| {
    let after = placement.without(from).without(taken).with(square, taker);
    after
      .king(turn)
      .is_some_and(|king| !after.attacked(king, !turn))
  })
}

/// A position is shown as its FEN.
impl fmt::Debug for Position {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "Position({self})")
  }
}

#[cfg(test)]
mod tests;
