#![deny(clippy::all)]

//! `@d0paminedriven/chessdown`: Chess960 for Node.
//!
//! This crate is the Node-API surface: this file holds the classes and the functions,
//! `types.rs` the values of a game that cross to JavaScript, `engine.rs` those of a
//! conversation with an engine, and `square.rs` the 64 squares by name. The rules are the
//! `chessdown` crate's, which knows nothing about Node.
//!
//! A move that cannot be played is an answer and not an error: `play` gives back why. What is
//! thrown is a caller's mistake, such as a start numbered 1200 or a FEN that holds no position.
//!
//! Everything answers at once, on the thread it is called on: a move is a few microseconds.
//! Only [`perft`] has a twin that returns a promise, since a deep count can take seconds.
//!
//! What a function does, a class does too. The functions that are asked about a position
//! are methods of a game, which answer about the position the game has reached. The two that
//! are asked about no position are on the class itself. And the one that is asked about an
//! engine is a method of a session, which answers about the engine it is talking to.
//!
//! A [`Session`] talks to no engine itself. It says what to send one and what its lines
//! mean, and whatever holds the engine does the sending and the reading.
//!
//! With the feature `stocked` there is something here that holds one: `Engine`, in
//! `stocked.rs`, which runs an engine as a program. That is the package
//! `@d0paminedriven/chessdown-stocked`, built from this crate for native targets alone,
//! since a program cannot be started from WebAssembly.

use napi::bindgen_prelude::{AsyncTask, Error, PromiseRaw, Result};
use napi::{Env, Task};
use napi_derive::napi;

mod engine;
mod square;
#[cfg(feature = "stocked")]
mod stocked;
mod types;

pub use engine::{
  Accepted, Analysis, Answer, Ask, Asked, EngineOptions, Evaluation, Failure, Limit, Odds,
  OfferedKind, OfferedOption, ScoreBound, SessionOutput, Unsupported,
};
pub use square::Square;
#[cfg(feature = "stocked")]
pub use stocked::{Answered, Engine, EngineCommand, EngineSettings, Named, Progress};
pub use types::{
  Color, Described, DrawReason, GameSnapshot, Line, MoveKind, PgnTag, Play, PositionView,
  Rejection, Role, Status, Wing,
};

// ── What a caller passes ────────────────────────────────────────────────────────────────────

fn invalid(message: impl Into<String>) -> Error {
  Error::new(napi::Status::InvalidArg, message.into())
}

/// The largest whole number a JS number holds exactly.
const SAFE: u64 = 9_007_199_254_740_991;

/// A JS number that has to be a whole number from `least` to `most`. A fraction, `NaN` and
/// `Infinity` are refused and not quietly cut down.
fn whole(value: f64, name: &str, least: u32, most: u32) -> Result<u32> {
  let fits = value.is_finite()
    && value.fract() == 0.0
    && value >= f64::from(least)
    && value <= f64::from(most);
  if !fits {
    return Err(invalid(format!(
      "{name} must be a whole number from {least} to {most}"
    )));
  }
  // Checked above to be a whole number in range, so the conversion keeps its value.
  Ok(value as u32)
}

/// A JS number that has to be a whole number from nought up, of any size a JS number holds
/// exactly. A fraction, a number below nought, `NaN` and `Infinity` are refused.
fn whole_count(value: f64, name: &str) -> Result<u64> {
  // The largest is a whole number a JS number holds, so it is itself as one.
  let fits = value.is_finite() && value.fract() == 0.0 && value >= 0.0 && value <= SAFE as f64;
  if !fits {
    return Err(invalid(format!(
      "{name} must be a whole number from 0 to {SAFE}"
    )));
  }
  // Checked above to be a whole number in range, so the conversion keeps its value.
  Ok(value as u64)
}

/// The start a number names.
fn start_of(id: f64) -> Result<chessdown::Position> {
  let number = whole(id, "id", 0, u32::from(chessdown::ScharnaglId::COUNT) - 1)?;
  u16::try_from(number)
    .ok()
    .and_then(|number| chessdown::ScharnaglId::try_from(number).ok())
    .map(chessdown::Position::start)
    .ok_or_else(|| invalid("id must be a whole number from 0 to 959"))
}

/// The position a FEN holds. What is wrong with it is said as the library says it.
fn position_of(fen: &str) -> Result<chessdown::Position> {
  fen
    .parse()
    .map_err(|refused: chessdown::FenError| invalid(refused.to_string()))
}

/// A count of positions as a JS number.
fn counted(positions: u64) -> Result<f64> {
  if positions > SAFE {
    return Err(Error::from_reason(
      "the count is larger than a number holds exactly",
    ));
  }
  // Checked above to be a whole number a JS number holds exactly.
  Ok(positions as f64)
}

/// A line of moves from a position, each told in full, as far as it can be played.
fn told(mut position: chessdown::Position, moves: &[String]) -> Line {
  let mut told = Vec::with_capacity(moves.len());
  for (index, text) in moves.iter().enumerate() {
    let described = text
      .parse::<chessdown::Move>()
      .map_err(|_| Rejection::Malformed)
      .and_then(|mv| position.describe(mv).map_err(|_| Rejection::Illegal));
    match described {
      Ok(described) => {
        position = described.after;
        told.push(Described::from(&described));
      }
      Err(reason) => {
        return Line::Rejected {
          reason,
          index: types::count(index),
          moves: told,
        };
      }
    }
  }
  Line::Described { moves: told }
}

/// The count of a position to a depth, made here and now.
fn count_from(position: &chessdown::Position, depth: f64) -> Result<f64> {
  counted(chessdown::perft(
    position,
    whole(depth, "depth", 0, u32::MAX)?,
  ))
}

/// The work of counting a position to a depth off the JS thread. The position is copied into
/// it, so it is the one asked about whatever becomes of the game it came from.
fn count_off_thread(position: chessdown::Position, depth: f64) -> Result<PerftTask> {
  Ok(PerftTask {
    position,
    depth: whole(depth, "depth", 0, u32::MAX)?,
  })
}

// ── Work that runs off the JS thread ────────────────────────────────────────────────────────

pub struct PerftTask {
  position: chessdown::Position,
  depth: u32,
}

#[napi]
impl Task for PerftTask {
  type Output = u64;
  type JsValue = f64;

  fn compute(&mut self) -> Result<Self::Output> {
    Ok(chessdown::perft(&self.position, self.depth))
  }

  fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
    counted(output)
  }
}

// ── What needs no game ──────────────────────────────────────────────────────────────────────

/// The position of one of the 960 starts, by its number: 518 is ordinary chess. The rights to
/// castle are written as the files of their rooks, as in `HAha`.
#[napi]
pub fn start_fen(id: f64) -> Result<String> {
  start_of(id).map(|start| start.to_string())
}

/// The number of the start a FEN holds, or `null` when it holds some other position.
#[napi]
pub fn scharnagl_of(fen: String) -> Result<Option<u32>> {
  let position = position_of(&fen)?;
  Ok(chessdown::ScharnaglId::of(&position).map(|id| u32::from(id.get())))
}

/// A line of moves from a position, each told in full: its notation, its squares, what it
/// took, and the position after it. The moves are written as an engine writes them, so this
/// is how an engine's line is shown without playing it into a game.
#[napi]
pub fn line(fen: String, moves: Vec<String>) -> Result<Line> {
  Ok(told(position_of(&fen)?, &moves))
}

/// How many ways a game can go on from a position for `depth` moves, each side's counted
/// singly. It is how one build's moves are checked against another's. A deep count takes
/// long, and this one is made on the thread that asks.
#[napi]
pub fn perft(fen: String, depth: f64) -> Result<f64> {
  count_from(&position_of(&fen)?, depth)
}

/// The same count, made off the thread that asks. What is wrong with the position or the
/// depth is thrown where they are passed, and not from the promise.
#[napi]
pub fn perft_async(fen: String, depth: f64) -> Result<AsyncTask<PerftTask>> {
  count_off_thread(position_of(&fen)?, depth).map(AsyncTask::new)
}

// ── A game ──────────────────────────────────────────────────────────────────────────────────

/// One game of Chess960: a start, the moves played from it, and what has come of it.
///
/// `play`, `undo` and `redo` change the game. Everything else looks at it and changes
/// nothing.
#[napi]
pub struct ChessDown {
  pub(crate) game: chessdown::Game,
}

#[napi]
impl ChessDown {
  /// A game from one of the 960 starts, by its number: 518 is ordinary chess.
  #[napi(factory)]
  pub fn start(id: f64) -> Result<Self> {
    Ok(ChessDown {
      game: chessdown::Game::new(start_of(id)?),
    })
  }

  /// A game from any position. The rights to castle may be spelled as the files of their
  /// rooks, `HAha`, or as ordinary chess spells them, `KQkq`.
  #[napi(factory)]
  pub fn from_fen(fen: String) -> Result<Self> {
    Ok(ChessDown {
      game: chessdown::Game::new(position_of(&fen)?),
    })
  }

  /// Plays a move, written as an engine writes it: `e2e4`, `a7a8q`, and for a castle the
  /// king's square and then its rook's, `g1h1`. Gives back the game after the move, or why
  /// the move was not played. Moves that were taken back are dropped.
  #[napi]
  pub fn play(&mut self, uci: String) -> Play {
    let Ok(mv) = uci.parse::<chessdown::Move>() else {
      return Play::Rejected {
        reason: Rejection::Malformed,
      };
    };
    match self.game.play(mv) {
      Ok(_) => Play::Played {
        snapshot: GameSnapshot::from(&self.game),
      },
      Err(chessdown::PlayError::Illegal(_)) => Play::Rejected {
        reason: Rejection::Illegal,
      },
      Err(chessdown::PlayError::GameOver) => Play::Rejected {
        reason: Rejection::GameOver,
      },
    }
  }

  /// Takes back the last move that stands, and gives back the game as it then is. With no
  /// move to take back the game is as it was, its revision included.
  #[napi]
  pub fn undo(&mut self) -> GameSnapshot {
    self.game.undo();
    GameSnapshot::from(&self.game)
  }

  /// Puts back the move last taken back, and gives back the game as it then is. With no move
  /// to put back the game is as it was, its revision included.
  #[napi]
  pub fn redo(&mut self) -> GameSnapshot {
    self.game.redo();
    GameSnapshot::from(&self.game)
  }

  /// The game as it stands.
  #[napi]
  pub fn snapshot(&self) -> GameSnapshot {
    GameSnapshot::from(&self.game)
  }

  /// The position after so many moves, from the start at 0 to the one the game has reached,
  /// or `null` past that. A move that was taken back is not looked at.
  #[napi]
  pub fn inspect(&self, ply: f64) -> Result<Option<PositionView>> {
    let ply = usize::try_from(whole(ply, "ply", 0, u32::MAX)?)
      .map_err(|_| invalid("ply is larger than this machine can count"))?;
    Ok(self.game.inspect(ply).map(|view| PositionView::from(&view)))
  }

  /// The game as a PGN. `Event`, `Site`, `Date`, `Round`, `White` and `Black` are written as
  /// given, or as a question mark each. A `Result` given as `1-0`, `0-1`, `1/2-1/2` or `*` is
  /// the result, which is how a game that was resigned gets one: otherwise the board's is
  /// written. Any other tag follows, in the order given.
  #[napi]
  pub fn pgn(&self, tags: Option<Vec<PgnTag>>) -> String {
    let tags = tags.unwrap_or_default();
    let pairs: Vec<(&str, &str)> = tags
      .iter()
      .map(|tag| (tag.name.as_str(), tag.value.as_str()))
      .collect();
    self.game.pgn(&pairs)
  }

  /// A line of moves from the position the game has reached, each told in full. Nothing is
  /// played. It is the function `line`, asked about this game's position.
  #[napi]
  pub fn line(&self, moves: Vec<String>) -> Line {
    told(*self.game.position(), &moves)
  }

  /// How many ways the game can go on from the position it has reached for `depth` moves,
  /// each side's counted singly. It is the function `perft`, asked about this game's position.
  #[napi]
  pub fn perft(&self, depth: f64) -> Result<f64> {
    count_from(self.game.position(), depth)
  }

  /// The same count, made off the thread that asks. It is of the position the game had
  /// reached when it was asked, and the game may go on while the count is made.
  #[napi]
  pub fn perft_async<'env>(&self, env: &'env Env, depth: f64) -> Result<PromiseRaw<'env, f64>> {
    // The work is started here, and its promise handed back. A task handed back to be
    // started keeps the game it came from borrowed until its promise settles, and a move
    // played meanwhile would be refused with an error. This work holds a copy of a position
    // and nothing of the game, so the game is free as soon as this returns.
    let counting = env.spawn(count_off_thread(*self.game.position(), depth)?)?;
    Ok(counting.promise_object())
  }

  /// The position of one of the 960 starts, by its number. It is the function `startFen`.
  #[napi]
  pub fn start_fen(id: f64) -> Result<String> {
    start_fen(id)
  }

  /// The number of the start a FEN holds, or `null` when it holds some other position. It is
  /// the function `scharnaglOf`.
  #[napi]
  pub fn scharnagl_of(fen: String) -> Result<Option<u32>> {
    scharnagl_of(fen)
  }
}

// ── A conversation with an engine ───────────────────────────────────────────────────────────

/// Whether an engine can be set to these options, by what it said it can be set to: `null`
/// when it can, and otherwise the first thing that is wrong, in the order the options are
/// written to an engine. `offered` is what a session hands out when its engine is named.
///
/// An engine says nothing when it is sent a value it does not take, so nothing but this would
/// notice. No options fit an engine that does not offer `UCI_Chess960`.
#[napi]
pub fn fit_options(
  options: EngineOptions,
  offered: Vec<OfferedOption>,
) -> Result<Option<Unsupported>> {
  let offered: Vec<chessdown::OfferedOption> = offered.into_iter().map(Into::into).collect();
  Ok(options.read()?.fit(&offered).err().map(Into::into))
}

/// A conversation with one engine, with no engine in it.
///
/// A session is told what happens, each thing as it happens: what a caller asks, each line
/// the engine wrote, and that the engine is gone. To each it answers with a list of what to
/// do: lines to send to the engine, in order, and what there is to tell the caller. Whatever
/// holds the engine does the sending and the reading, and that is all it has to do.
///
/// One position is searched at a time, and requests wait their turn. Every request is
/// answered once, with the game and the position it was asked about beside the answer.
///
/// One session is for one running engine, from its first line to its last.
#[napi]
pub struct Session {
  session: chessdown::Session,
}

impl Default for Session {
  fn default() -> Self {
    Session::new()
  }
}

#[napi]
impl Session {
  /// A conversation in which nothing has been said.
  #[napi(constructor)]
  pub fn new() -> Self {
    Session {
      session: chessdown::Session::new(),
    }
  }

  /// Greets the engine, if it has not been. The first request does this by itself, so it is
  /// for a caller that wants the engine's name before it asks anything.
  #[napi]
  pub fn start(&mut self) -> Vec<SessionOutput> {
    engine::outputs(&self.session.start())
  }

  /// Asks what the engine finds in a position of a game. Gives the request's number and what
  /// to do about it now, or `null` when the game has no such position, and then nothing was
  /// asked. The game may go on at once: the request is about the game as it stood.
  #[napi]
  pub fn ask(&mut self, game: &ChessDown, ask: Ask) -> Result<Option<Accepted>> {
    let ask = ask.read()?;
    let made = self.session.ask(ask.request(&game.game));
    Ok(made.map(|(request, outputs)| Accepted {
      request: request.into(),
      outputs: engine::outputs(&outputs),
    }))
  }

  /// Takes a request back, by its number. It is answered at once, as cancelled, and nothing
  /// more is said of it. A search that was running for it is told to stop. A request that
  /// has its answer already, or that there never was, is left alone.
  #[napi]
  pub fn cancel(&mut self, request: f64) -> Result<Vec<SessionOutput>> {
    let request = whole(request, "request", 0, u32::MAX)?;
    Ok(engine::outputs(&self.session.cancel(request.into())))
  }

  /// Hears one line the engine wrote, without the end of the line. A line nothing waits for
  /// is passed over.
  #[napi]
  pub fn read(&mut self, line: String) -> Vec<SessionOutput> {
    engine::outputs(&self.session.read(&line))
  }

  /// Hears that the engine is gone, and why: its program ended, or it stopped answering,
  /// which only what holds the engine can notice. Every request that waits is answered as
  /// failed, and so is every one asked after. Nothing more is sent.
  #[napi]
  pub fn gone(&mut self, reason: String) -> Vec<SessionOutput> {
    engine::outputs(&self.session.gone(&reason))
  }

  /// Whether the engine of this session can be set to these options. It is the function
  /// `fitOptions`, asked about what this engine said it can be set to. Until the engine is
  /// named that is nothing, and no options fit.
  #[napi]
  pub fn fit_options(&self, options: EngineOptions) -> Result<Option<Unsupported>> {
    Ok(
      options
        .read()?
        .fit(self.session.offered())
        .err()
        .map(Into::into),
    )
  }
}
