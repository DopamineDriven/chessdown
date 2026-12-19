//! What crosses to JavaScript: each of the library's values as a plain object or a string, and
//! how it is made from the library's own.
//!
//! A kind of thing that is one of a few is a string, and TypeScript has it as a union of those
//! strings. A thing that is one of several shapes is an object with a `type` that says which.
//! Something that may be missing is `null` when it is.

use napi_derive::napi;

use crate::square::Square;

#[napi(string_enum = "lowercase")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
  White,
  Black,
}

impl From<chessdown::Color> for Color {
  fn from(color: chessdown::Color) -> Self {
    match color {
      chessdown::Color::White => Color::White,
      chessdown::Color::Black => Color::Black,
    }
  }
}

/// A kind of piece.
#[napi(string_enum = "lowercase")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
  Pawn,
  Knight,
  Bishop,
  Rook,
  Queen,
  King,
}

impl From<chessdown::Role> for Role {
  fn from(role: chessdown::Role) -> Self {
    match role {
      chessdown::Role::Pawn => Role::Pawn,
      chessdown::Role::Knight => Role::Knight,
      chessdown::Role::Bishop => Role::Bishop,
      chessdown::Role::Rook => Role::Rook,
      chessdown::Role::Queen => Role::Queen,
      chessdown::Role::King => Role::King,
    }
  }
}

/// The way a king castles: `king` toward the h-file, written `O-O`, and `queen` toward the
/// a-file, written `O-O-O`.
#[napi(string_enum = "lowercase")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wing {
  King,
  Queen,
}

impl From<chessdown::Wing> for Wing {
  fn from(wing: chessdown::Wing) -> Self {
    match wing {
      chessdown::Wing::King => Wing::King,
      chessdown::Wing::Queen => Wing::Queen,
    }
  }
}

/// Why a game is drawn without anyone saying so.
#[napi(string_enum = "camelCase")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawReason {
  /// The side to move is not in check and has no move.
  Stalemate,
  /// Neither side has the pieces to mate.
  InsufficientMaterial,
  /// The position stands for the fifth time.
  FivefoldRepetition,
  /// Each side has made seventy-five moves since a pawn moved or a piece was taken.
  SeventyFiveMoves,
}

impl From<chessdown::DrawReason> for DrawReason {
  fn from(reason: chessdown::DrawReason) -> Self {
    match reason {
      chessdown::DrawReason::Stalemate => DrawReason::Stalemate,
      chessdown::DrawReason::InsufficientMaterial => DrawReason::InsufficientMaterial,
      chessdown::DrawReason::FivefoldRepetition => DrawReason::FivefoldRepetition,
      chessdown::DrawReason::SeventyFiveMoves => DrawReason::SeventyFiveMoves,
    }
  }
}

/// What has come of a game. A position that has stood three times, and fifty moves without a
/// capture or a pawn move, end nothing: `repetitions` and `halfmoveClock` say when a player
/// may claim a draw.
#[napi(discriminant_case = "camelCase", object_from_js = false)]
pub enum Status {
  /// It can go on.
  Ongoing,
  /// The side to move is in check and has no move.
  Checkmate { winner: Color },
  /// It has ended with no winner.
  Draw { reason: DrawReason },
}

impl From<chessdown::Status> for Status {
  fn from(status: chessdown::Status) -> Self {
    match status {
      chessdown::Status::Ongoing => Status::Ongoing,
      chessdown::Status::Checkmate { winner } => Status::Checkmate {
        winner: winner.into(),
      },
      chessdown::Status::Draw(reason) => Status::Draw {
        reason: reason.into(),
      },
    }
  }
}

/// What a move does besides taking a piece from one square to another.
#[napi(discriminant_case = "camelCase", object_from_js = false)]
pub enum MoveKind {
  /// Nothing more: the piece goes to its square and takes what stands there.
  Normal,
  /// A pawn takes the pawn that has just passed it. The pawn taken stands on `pawn`, and not
  /// on the square its taker goes to.
  EnPassant { pawn: Square },
  /// The king and a rook both move. The move itself goes from the king's square to the rook's,
  /// so `rookFrom` is the move's `to`. The king lands on `kingTo` and the rook on `rookTo`.
  /// Either may be the square it already stands on.
  Castle {
    wing: Wing,
    king_to: Square,
    rook_from: Square,
    rook_to: Square,
  },
}

impl From<chessdown::MoveKind> for MoveKind {
  fn from(kind: chessdown::MoveKind) -> Self {
    match kind {
      chessdown::MoveKind::Normal => MoveKind::Normal,
      chessdown::MoveKind::EnPassant { pawn } => MoveKind::EnPassant { pawn: pawn.into() },
      chessdown::MoveKind::Castle {
        wing,
        king_to,
        rook_from,
        rook_to,
      } => MoveKind::Castle {
        wing: wing.into(),
        king_to: king_to.into(),
        rook_from: rook_from.into(),
        rook_to: rook_to.into(),
      },
    }
  }
}

/// A legal move told in full, in the position it is played in.
#[napi(object, object_from_js = false, use_nullable = true)]
pub struct Described {
  /// The move as an engine writes it: two squares, and the letter of the piece a pawn
  /// becomes. A castle is the king's square and then its rook's: `g1h1`.
  pub uci: String,
  /// The move as a person writes it: `Nf3`, `O-O`, `exd5#`.
  pub san: String,
  pub from: Square,
  pub to: Square,
  /// The kind of piece that moves. For a castle that is the king.
  pub piece: Role,
  /// The kind of piece it takes.
  pub captured: Option<Role>,
  /// What a pawn becomes on the last rank.
  pub promotion: Option<Role>,
  pub kind: MoveKind,
  /// The position after the move.
  pub fen: String,
}

impl From<&chessdown::Described> for Described {
  fn from(described: &chessdown::Described) -> Self {
    Described {
      uci: described.mv.to_string(),
      san: described.san.clone(),
      from: described.mv.from.into(),
      to: described.mv.to.into(),
      piece: described.role.into(),
      captured: described.captured.map(Into::into),
      promotion: described.mv.promotion.map(Into::into),
      kind: described.kind.into(),
      fen: described.after.to_string(),
    }
  }
}

/// One position of a game, with what the game knows about it.
#[napi(object, object_from_js = false, use_nullable = true)]
pub struct PositionView {
  /// How many moves were played to reach it. The start is 0.
  pub ply: u32,
  pub fen: String,
  /// The side to move.
  pub turn: Color,
  /// Whether the side to move is in check.
  pub check: bool,
  /// Every move the side to move may make.
  pub legal_moves: Vec<Described>,
  /// The move that gave the position. The start has none.
  pub last_move: Option<Described>,
  /// How often the position has stood in the game up to here, this time included.
  pub repetitions: u32,
  /// How many moves, counted singly, since a pawn moved or a piece was taken.
  pub halfmove_clock: u32,
}

impl From<&chessdown::View<'_>> for PositionView {
  fn from(view: &chessdown::View<'_>) -> Self {
    let position = view.position;
    PositionView {
      ply: count(view.ply),
      fen: position.to_string(),
      turn: position.turn().into(),
      check: position.is_check(),
      legal_moves: position
        .described_moves()
        .iter()
        .map(Described::from)
        .collect(),
      last_move: view.last_move.map(Described::from),
      repetitions: count(view.repetitions),
      halfmove_clock: u32::from(position.halfmove_clock()),
    }
  }
}

/// A game as it stands: its start, the moves that stand, and the position it has reached.
#[napi(object, object_from_js = false, use_nullable = true)]
pub struct GameSnapshot {
  /// A number that goes up by one each time a move is played, taken back or put back. Two
  /// snapshots with the same number are of the same game.
  pub revision: u32,
  /// The number of the start, from 0 to 959, when the game began at one of the 960.
  pub start_id: Option<u32>,
  pub start_fen: String,
  /// The moves that stand, in order.
  pub moves: Vec<Described>,
  pub can_undo: bool,
  pub can_redo: bool,
  /// The position the game has reached.
  pub live: PositionView,
  pub status: Status,
}

impl From<&chessdown::Game> for GameSnapshot {
  fn from(game: &chessdown::Game) -> Self {
    GameSnapshot {
      revision: game.revision(),
      start_id: game.start_id().map(|id| u32::from(id.get())),
      start_fen: game.start().to_string(),
      moves: game.moves().iter().map(Described::from).collect(),
      can_undo: game.can_undo(),
      can_redo: game.can_redo(),
      live: PositionView::from(&game.live()),
      status: game.status().into(),
    }
  }
}

/// Why a move was not played.
#[napi(string_enum = "camelCase")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
  /// The text is no move: two squares, and a letter for what a pawn becomes.
  Malformed,
  /// The position does not allow the move.
  Illegal,
  /// The game has ended.
  GameOver,
}

/// What came of playing a move: the game after it, or why it was not played.
// One of these is made, turned into a JS object and dropped, so the room the larger shape
// takes costs nothing that a box would save.
#[napi(discriminant_case = "camelCase", object_from_js = false)]
#[allow(clippy::large_enum_variant)]
pub enum Play {
  Played { snapshot: GameSnapshot },
  Rejected { reason: Rejection },
}

/// A line of moves told in full, or as far as it could be told.
#[napi(discriminant_case = "camelCase", object_from_js = false)]
pub enum Line {
  Described {
    moves: Vec<Described>,
  },
  /// One of the moves could not be played: the one at `index`, counted from 0, which is
  /// `malformed` or `illegal`. `moves` holds those before it.
  Rejected {
    reason: Rejection,
    index: u32,
    moves: Vec<Described>,
  },
}

/// A tag of a PGN: `White` and a name, `Date` and a date.
#[napi(object, object_to_js = false)]
pub struct PgnTag {
  pub name: String,
  pub value: String,
}

/// A count as a JS number. A game ends by itself long before it has this many of anything.
pub fn count(of: usize) -> u32 {
  u32::try_from(of).unwrap_or(u32::MAX)
}
