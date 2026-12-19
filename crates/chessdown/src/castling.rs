//! Which rooks a king may still castle with.
//!
//! In Chess960 a rook can start on almost any file, so a right is kept as the file its rook
//! stands on, and not as a yes or a no.

use std::fmt;

use crate::bitboard::Bitboard;
use crate::moves::Move;
use crate::piece::Color;
use crate::position::Position;
use crate::square::{File, Square};

/// The way a king castles: toward the h-file, written `O-O`, or toward the a-file, written
/// `O-O-O`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Wing {
  King,
  Queen,
}

impl Wing {
  /// Both wings, the king's first.
  pub const ALL: [Wing; 2] = [Wing::King, Wing::Queen];

  pub(crate) const fn index(self) -> u8 {
    // The enum is `repr(u8)` and its variants are numbered in order, so this reads the number.
    self as u8
  }

  /// The file a king lands on when it castles on this wing, wherever it started.
  pub const fn king_file(self) -> File {
    match self {
      Wing::King => File::G,
      Wing::Queen => File::C,
    }
  }

  /// The file a rook lands on when its king castles on this wing, wherever it started.
  pub const fn rook_file(self) -> File {
    match self {
      Wing::King => File::F,
      Wing::Queen => File::D,
    }
  }
}

/// The rights to castle that both sides still hold.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct CastlingRights {
  /// The file of the rook, by color and then by wing.
  rooks: [[Option<File>; 2]; 2],
}

impl CastlingRights {
  /// Nobody may castle.
  pub const NONE: CastlingRights = CastlingRights {
    rooks: [[None; 2]; 2],
  };

  /// The file of the rook this color may still castle with on this wing.
  pub fn rook_file(self, color: Color, wing: Wing) -> Option<File> {
    self.rooks[usize::from(color.index())][usize::from(wing.index())]
  }

  /// The rights that a test keeps. It is asked about each by its color and its rook's file.
  pub(crate) fn keep(self, mut keeps: impl FnMut(Color, File) -> bool) -> CastlingRights {
    let mut kept = self;
    for color in Color::ALL {
      for right in &mut kept.rooks[usize::from(color.index())] {
        *right = right.filter(|file| keeps(color, *file));
      }
    }
    kept
  }

  /// The same rights and this one as well.
  pub(crate) fn with(mut self, color: Color, wing: Wing, rook: File) -> CastlingRights {
    self.rooks[usize::from(color.index())][usize::from(wing.index())] = Some(rook);
    self
  }
}

/// The rights are shown by rook file: `{White: [Some(H), Some(A)], Black: [None, None]}`.
impl fmt::Debug for CastlingRights {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_map()
      .entries(Color::ALL.into_iter().zip(self.rooks))
      .finish()
  }
}

/// The castle the side to move may make on a wing, as the king's square and then the rook's.
///
/// The king lands on the g-file or the c-file and the rook on the f-file or the d-file, on
/// their own back rank, wherever each started. For that the side must hold the right, and
///
/// 1. every square the king or the rook crosses or lands on is empty, the two of them aside;
/// 2. the king is not in check, and no square it crosses or lands on is attacked.
///
/// Both are judged with the king and that rook lifted off the board. Neither is in the other's
/// way. And a rook may be all that stands between its king and a piece behind it on the rank:
/// once the rook has castled away, that piece attacks the squares the rook was shielding.
pub(crate) fn castle(position: &Position, wing: Wing) -> Option<Move> {
  let us = position.turn;
  let rank = us.back_rank();
  let king = position.placement.king(us)?;
  let rook = Square::new(position.castling.rook_file(us, wing)?, rank);
  let king_path = span(king, Square::new(wing.king_file(), rank));
  let rook_path = span(rook, Square::new(wing.rook_file(), rank));
  let lifted = position.placement.without(king).without(rook);
  let clear = ((king_path | rook_path) & lifted.occupied()).is_empty();
  let safe = king_path
    .into_iter()
    .all(|square| !lifted.attacked(square, !us));
  (clear && safe).then_some(Move {
    from: king,
    to: rook,
    promotion: None,
  })
}

/// The squares of one rank from a square to another, both of them included.
fn span(from: Square, to: Square) -> Bitboard {
  let (low, high) = (from.file().min(to.file()), from.file().max(to.file()));
  File::ALL
    .into_iter()
    .filter(|file| (low..=high).contains(file))
    .map(|file| Square::new(file, from.rank()))
    .fold(Bitboard::EMPTY, Bitboard::with)
}
