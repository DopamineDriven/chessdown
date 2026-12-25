//! What can be wrong with what was handed over.

use crate::castling::Wing;
use crate::moves::Move;
use crate::piece::Color;
use crate::square::{File, Square};

/// Text that names no square. A square is a file letter from `a` to `h` and a rank digit from
/// `1` to `8`, as in `e4`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not a square from a1 to h8")]
pub struct ParseSquareError(pub(crate) String);

/// Text that is no move. A move is two squares and, for a pawn reaching the last rank, the
/// letter of the piece it becomes: `e2e4`, `a7a8q`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not a move such as e2e4 or a7a8q")]
pub struct ParseMoveError(pub(crate) String);

/// A move the position it was played in does not allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0} is not a legal move here")]
pub struct IllegalMove(pub Move);

/// Why a game did not take a move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PlayError {
  #[error("{0} is not a legal move here")]
  Illegal(Move),
  #[error("the game has ended")]
  GameOver,
}

/// Text that names no one legal move of the position it was read in.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SanError {
  #[error("{0:?} is not written the way a move is")]
  Unreadable(String),
  #[error("no legal move here is written {0:?}")]
  Illegal(String),
  #[error("more than one legal move here could be written {0:?}")]
  Ambiguous(String),
}

/// A game in a PGN that could not be read, with the line of the text where it went wrong.
/// Lines are counted from 1, and so are the moves of a game: White's first is move 1 and
/// Black's reply is move 2.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PgnError {
  #[error("line {line}: a tag is written `[Name \"value\"]` on one line")]
  Tag { line: usize },
  #[error("line {line}: a comment or a side line opens here and is never closed")]
  Unclosed { line: usize },
  #[error("line {line}: the FEN tag holds no position a game can start from: {source}")]
  Start { line: usize, source: FenError },
  #[error("line {line}: move {ply} of the game: {source}")]
  Move {
    line: usize,
    ply: usize,
    source: SanError,
  },
  #[error("line {line}: {san:?} is move {ply} of a game that had ended before it")]
  AfterTheEnd {
    line: usize,
    ply: usize,
    san: String,
  },
}

/// A number that names no Chess960 starting position. They are numbered from 0 to 959.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0} is not a Chess960 start: they are numbered from 0 to 959")]
pub struct InvalidScharnaglId(pub(crate) u16);

/// Text that is not a FEN, or a FEN whose position cannot be.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FenError {
  #[error("a FEN has six fields and this has {0}")]
  Fields(usize),
  #[error("{0:?} does not place pieces on eight ranks of eight squares")]
  Placement(String),
  #[error("the side to move is `w` or `b`, not {0:?}")]
  Turn(String),
  #[error("{0:?} gives a right to castle that no king and rook on the board can hold")]
  Castling(String),
  #[error("{0:?} is not an en passant square, which is a square or `-`")]
  EnPassant(String),
  #[error("{0:?} is not a count of moves since a pawn moved or a piece was taken")]
  HalfmoveClock(String),
  #[error("{0:?} is not a move number")]
  FullmoveNumber(String),
  #[error(transparent)]
  Position(#[from] PositionError),
}

/// Pieces, rights and counters that are each well formed and cannot be one position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PositionError {
  #[error("{color} has {count} kings and must have one")]
  Kings { color: Color, count: u32 },
  #[error("{color} has {count} pawns, and a side starts with eight")]
  TooManyPawns { color: Color, count: u32 },
  #[error(
    "{color} has {count} more queens, rooks, bishops and knights than it started with, and too few of its pawns are gone to have become them"
  )]
  TooManyPromoted { color: Color, count: u32 },
  #[error("a pawn stands on {0}, and no pawn can be on the first or the eighth rank")]
  PawnOnBackRank(Square),
  #[error("{color} cannot hold a right to castle with a rook on the {file}-file")]
  Castling {
    color: Color,
    wing: Wing,
    file: File,
  },
  #[error("{0} is in check and it is not {0}'s move")]
  OpponentInCheck(Color),
  #[error("no pawn can have just passed over {0} by moving two squares")]
  EnPassant(Square),
}

/// Why a search has nothing to end it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LimitError {
  /// No depth, no count of nodes and no time was given.
  #[error("a search needs a depth, a count of nodes or a time to end by itself")]
  NoLimit,
  /// One of them was nought, which an engine takes for no limit at all.
  #[error("a limit of nothing is no limit to an engine, which then searches until it is stopped")]
  Zero,
}

/// Why an engine cannot be set as it was asked to be, by what it says it can be set to.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OptionError {
  /// The engine has no such option, or has one of that name that is another kind of
  /// thing: a number where a switch was meant.
  #[error("the engine has no option {option} to set")]
  NotOffered { option: String },
  /// The engine has the option and does not take this value for it. An end of the range
  /// the engine did not give is `None`.
  #[error("the engine takes {} for {option}, and not {value}", range(*.min, *.max))]
  OutOfRange {
    option: String,
    value: i64,
    min: Option<i64>,
    max: Option<i64>,
  },
}

/// A range of numbers in words, for an error's text.
fn range(min: Option<i64>, max: Option<i64>) -> String {
  match (min, max) {
    (Some(min), Some(max)) => format!("{min} to {max}"),
    (Some(min), None) => format!("{min} or more"),
    (None, Some(max)) => format!("{max} or less"),
    (None, None) => "any number".to_owned(),
  }
}
