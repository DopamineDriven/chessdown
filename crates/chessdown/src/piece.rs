//! The two colors, the six kinds of piece, and a piece of one color and kind.

use std::fmt;
use std::ops::Not;

use crate::square::Rank;

/// A side of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Color {
  White,
  Black,
}

impl Color {
  /// Both colors, White first.
  pub const ALL: [Color; 2] = [Color::White, Color::Black];

  pub(crate) const fn index(self) -> u8 {
    // The enum is `repr(u8)` and its variants are numbered in order, so this reads the number.
    self as u8
  }

  /// The way this color's pawns move, as ranks toward the eighth: 1 for White, -1 for Black.
  pub(crate) const fn forward(self) -> i8 {
    match self {
      Color::White => 1,
      Color::Black => -1,
    }
  }

  /// Where the color's pieces start, and where its king and rooks castle.
  pub const fn back_rank(self) -> Rank {
    match self {
      Color::White => Rank::First,
      Color::Black => Rank::Eighth,
    }
  }
}

/// The other color: `!Color::White` is `Color::Black`.
impl Not for Color {
  type Output = Color;

  fn not(self) -> Color {
    match self {
      Color::White => Color::Black,
      Color::Black => Color::White,
    }
  }
}

impl fmt::Display for Color {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Color::White => "White",
      Color::Black => "Black",
    })
  }
}

/// A kind of piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Role {
  Pawn,
  Knight,
  Bishop,
  Rook,
  Queen,
  King,
}

impl Role {
  /// Every kind, from the pawn to the king.
  pub const ALL: [Role; 6] = [
    Role::Pawn,
    Role::Knight,
    Role::Bishop,
    Role::Rook,
    Role::Queen,
    Role::King,
  ];

  pub(crate) const fn index(self) -> u8 {
    // The enum is `repr(u8)` and its variants are numbered in order, so this reads the number.
    self as u8
  }

  /// The kind's letter in lower case, as a FEN writes a black piece.
  pub const fn char(self) -> char {
    match self {
      Role::Pawn => 'p',
      Role::Knight => 'n',
      Role::Bishop => 'b',
      Role::Rook => 'r',
      Role::Queen => 'q',
      Role::King => 'k',
    }
  }

  /// The kind a lower-case letter names.
  pub fn from_char(letter: char) -> Option<Role> {
    Role::ALL.into_iter().find(|role| role.char() == letter)
  }
}

/// A piece: a kind, of a color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Piece {
  pub color: Color,
  pub role: Role,
}

impl Piece {
  /// The piece's letter as a FEN writes it: upper case for White, lower for Black.
  pub const fn char(self) -> char {
    match self.color {
      Color::White => self.role.char().to_ascii_uppercase(),
      Color::Black => self.role.char(),
    }
  }

  /// The piece a FEN's letter names.
  pub fn from_char(letter: char) -> Option<Piece> {
    let color = if letter.is_ascii_uppercase() {
      Color::White
    } else {
      Color::Black
    };
    Role::from_char(letter.to_ascii_lowercase()).map(|role| Piece { color, role })
  }
}

#[cfg(test)]
mod tests;
