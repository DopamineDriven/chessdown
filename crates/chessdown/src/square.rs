//! The board's sixty-four squares, and the file and rank each lies on.

use std::fmt;
use std::str::FromStr;

use crate::error::ParseSquareError;

/// A file of the board, from `a` on White's left to `h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum File {
  A,
  B,
  C,
  D,
  E,
  F,
  G,
  H,
}

impl File {
  /// Every file, from `a` to `h`.
  pub const ALL: [File; 8] = [
    File::A,
    File::B,
    File::C,
    File::D,
    File::E,
    File::F,
    File::G,
    File::H,
  ];

  /// The file's place along a rank: 0 for `a`, 7 for `h`.
  pub const fn index(self) -> u8 {
    // The enum is `repr(u8)` and its variants are numbered in order, so this reads the number.
    self as u8
  }

  /// The file at a place along a rank, when there is one.
  pub fn from_index(index: u8) -> Option<File> {
    File::ALL.get(usize::from(index)).copied()
  }

  /// The file's letter, in lower case.
  pub const fn char(self) -> char {
    match self {
      File::A => 'a',
      File::B => 'b',
      File::C => 'c',
      File::D => 'd',
      File::E => 'e',
      File::F => 'f',
      File::G => 'g',
      File::H => 'h',
    }
  }

  /// The file a lower-case letter names.
  pub fn from_char(letter: char) -> Option<File> {
    File::ALL.into_iter().find(|file| file.char() == letter)
  }
}

impl fmt::Display for File {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}", self.char())
  }
}

/// A rank of the board, from White's first to the eighth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Rank {
  First,
  Second,
  Third,
  Fourth,
  Fifth,
  Sixth,
  Seventh,
  Eighth,
}

impl Rank {
  /// Every rank, from the first to the eighth.
  pub const ALL: [Rank; 8] = [
    Rank::First,
    Rank::Second,
    Rank::Third,
    Rank::Fourth,
    Rank::Fifth,
    Rank::Sixth,
    Rank::Seventh,
    Rank::Eighth,
  ];

  /// The rank's place up the board: 0 for the first, 7 for the eighth.
  pub const fn index(self) -> u8 {
    // The enum is `repr(u8)` and its variants are numbered in order, so this reads the number.
    self as u8
  }

  /// The rank at a place up the board, when there is one.
  pub fn from_index(index: u8) -> Option<Rank> {
    Rank::ALL.get(usize::from(index)).copied()
  }

  /// The rank's digit.
  pub const fn char(self) -> char {
    match self {
      Rank::First => '1',
      Rank::Second => '2',
      Rank::Third => '3',
      Rank::Fourth => '4',
      Rank::Fifth => '5',
      Rank::Sixth => '6',
      Rank::Seventh => '7',
      Rank::Eighth => '8',
    }
  }

  /// The rank a digit names.
  pub fn from_char(digit: char) -> Option<Rank> {
    Rank::ALL.into_iter().find(|rank| rank.char() == digit)
  }
}

impl fmt::Display for Rank {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}", self.char())
  }
}

/// One square of the board.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Square {
  file: File,
  rank: Rank,
}

impl Square {
  pub const fn new(file: File, rank: Rank) -> Square {
    Square { file, rank }
  }

  pub const fn file(self) -> File {
    self.file
  }

  pub const fn rank(self) -> Rank {
    self.rank
  }

  /// The square's place on the board, counting along each rank from the a-file: 0 for a1, 7
  /// for h1, 63 for h8.
  pub(crate) const fn index(self) -> u8 {
    self.rank.index() * 8 + self.file.index()
  }

  /// The square at a place on the board, when there is one. It takes the width a count of bits
  /// comes in.
  pub(crate) fn from_index(index: u32) -> Option<Square> {
    let index = u8::try_from(index).ok()?;
    Some(Square {
      file: File::from_index(index % 8)?,
      rank: Rank::from_index(index / 8)?,
    })
  }

  /// The square this many files toward the h-file and this many ranks toward the eighth, when
  /// that is still on the board. Either count may be negative.
  pub fn offset(self, files: i8, ranks: i8) -> Option<Square> {
    let file = i8::try_from(self.file.index()).ok()?.checked_add(files)?;
    let rank = i8::try_from(self.rank.index()).ok()?.checked_add(ranks)?;
    Some(Square {
      file: File::from_index(u8::try_from(file).ok()?)?,
      rank: Rank::from_index(u8::try_from(rank).ok()?)?,
    })
  }
}

impl fmt::Display for Square {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}{}", self.file, self.rank)
  }
}

/// A square is shown by its name: a list of them reads as `[e4, f6]`.
impl fmt::Debug for Square {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(self, f)
  }
}

impl FromStr for Square {
  type Err = ParseSquareError;

  fn from_str(text: &str) -> Result<Square, ParseSquareError> {
    let mut letters = text.chars();
    match (letters.next(), letters.next(), letters.next()) {
      (Some(file), Some(rank), None) => File::from_char(file)
        .zip(Rank::from_char(rank))
        .map(|(file, rank)| Square { file, rank }),
      _ => None,
    }
    .ok_or_else(|| ParseSquareError(text.to_owned()))
  }
}

#[cfg(test)]
mod tests;
