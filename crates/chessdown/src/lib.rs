//! Chess960: the positions of a game, the moves between them, and how both are written.
//!
//! [`Position`] is one position: where the pieces stand, whose move it is, which rooks a king
//! may still castle with, and the two counters. [`Position::start`] sets up any of the 960
//! starting positions from its [`ScharnaglId`], and [`ScharnaglId::of`] gives the number back.
//! A position is read from a FEN with `parse` and written as one with `to_string`. Reading takes
//! the castling field as Shredder-FEN, X-FEN or ordinary FEN spell it. Writing is always
//! Shredder-FEN, which names each right by the file of its rook.
//!
//! [`Position::legal_moves`] lists the moves a position allows and [`Position::play`] gives the
//! position after one, leaving the first as it was. A [`Move`] is written as a Chess960 engine
//! writes it: two squares, and for a castle the king's square and then its rook's.
//! [`Position::san`] writes a move as a person does, `Nf3` or `O-O`, and
//! [`Position::parse_san`] reads one. [`perft`] counts the ways a game can go on, which is how
//! the moves are checked against other programs.
//!
//! [`Game`] is a game: a start and the moves played from it. [`Game::play`] adds a move,
//! [`Game::undo`] takes the last one back and [`Game::redo`] puts it back, and
//! [`Game::inspect`] looks at any earlier position without changing anything.
//! [`Game::status`] says whether the game can go on. It ends by itself at a mate, a stalemate,
//! a position nobody can win, a position standing for the fifth time, and seventy-five moves
//! by each side without a capture or a pawn move. A move is given back as a [`Described`]:
//! the move, its notation, what it took, and where a castle's rook went. [`Game::pgn`] writes
//! a game as a PGN and [`PgnReader`] reads the games of one.
//!
//! A chess engine is talked to in lines of text, by the protocol called UCI. [`Game::uci_position`],
//! [`Limit::go`] and [`EngineOptions::commands`] write what an engine is told, and
//! [`EngineLine::read`] reads a line it wrote: what it can be set to, in an [`OfferedOption`],
//! how its search stands, in an [`Info`], and the move it would play. [`EngineOptions::fit`]
//! says whether an engine can be set as asked, by what it offered. [`Analysis`] is what the
//! engine found, read against the position it was asked about: the score from White's side,
//! and its line of play as moves told in full.
//! All of this is text, and starts no engine.
//!
//! [`Session`] keeps a conversation with a running engine in order, and starts none either.
//! It is told what a caller asks, each line the engine wrote, and when the engine is gone,
//! and answers with the lines to send and what to tell the caller. One position is searched
//! at a time, a search that is taken back is waited out before the next begins, and every
//! [`Answer`] comes with the game and the position it was asked about.
//!
//! A position that could not arise in a game is refused when it is read: a FEN says why in a
//! [`FenError`], and never panics. Nothing here opens a file, reads a clock or depends on Node.

mod analysis;
mod attacks;
mod bitboard;
mod castling;
mod described;
mod error;
mod fen;
#[cfg(test)]
mod fixtures;
mod game;
mod moves;
mod perft;
mod pgn;
mod piece;
mod position;
mod san;
mod session;
mod square;
mod start;
#[cfg(test)]
mod testing;
mod uci;

pub use analysis::{Analysis, Evaluation, Odds};
pub use castling::{CastlingRights, Wing};
pub use described::{Described, MoveKind};
pub use error::{
  FenError, IllegalMove, InvalidScharnaglId, LimitError, OptionError, ParseMoveError,
  ParseSquareError, PgnError, PlayError, PositionError, SanError,
};
pub use game::{DrawReason, Game, Status, View};
pub use moves::{Move, MoveList};
pub use perft::perft;
pub use pgn::{PgnGame, PgnReader};
pub use piece::{Color, Piece, Role};
pub use position::Position;
pub use session::{Answer, Asked, Failure, Request, RequestId, Session, SessionOutput};
pub use square::{File, Rank, Square};
pub use start::ScharnaglId;
pub use uci::{
  EngineLine, EngineOptions, Info, Limit, OfferedKind, OfferedOption, Score, ScoreBound, Wdl,
};
