//! What crosses to JavaScript of a conversation with an engine: what a caller asks for, and
//! what a session answers with.
//!
//! What a caller hands over may leave a part out, and a part left out is as the engine
//! starts. What comes back has `null` for a part that is missing, as everywhere else here.
//!
//! A number an engine counts in, such as the positions it looked at, crosses as a JS number.
//! Those hold every whole number up to 9,007,199,254,740,991 exactly, which is more
//! positions than an engine looks at in a lifetime.

use napi::bindgen_prelude::Result;
use napi_derive::napi;

use crate::types::{Color, Described, Status};
use crate::{SAFE, invalid, whole, whole_count};

/// A count as a JS number.
fn number(count: u64) -> f64 {
  // No more than the largest whole number a JS number holds exactly.
  count.min(SAFE) as f64
}

// ── What a caller asks for ──────────────────────────────────────────────────────────────────

/// How far a search goes before it ends by itself: so many plies deep, so many positions
/// looked at, so many milliseconds, or more than one of these. With several, the search ends
/// at the first it reaches, so a depth can be asked for with a time it may not outlast.
///
/// At least one has to be given, and none may be nought: an engine takes a search with no
/// limit, or a limit of nothing, for one to go on until it is stopped.
#[napi(object, object_to_js = false)]
pub struct Limit {
  /// So many plies deep.
  pub depth: Option<f64>,
  /// So many positions looked at.
  pub nodes: Option<f64>,
  /// So many milliseconds, as a whole number.
  pub move_time_ms: Option<f64>,
}

impl Limit {
  /// The limit as the library has it. Thrown for a number that is no whole number, and for
  /// a limit that would end no search.
  pub fn read(self) -> Result<chessdown::Limit> {
    let depth = self
      .depth
      .map(|plies| whole(plies, "limit.depth", 0, u32::MAX))
      .transpose()?;
    let nodes = self
      .nodes
      .map(|nodes| whole_count(nodes, "limit.nodes"))
      .transpose()?;
    let move_time = self
      .move_time_ms
      .map(|milliseconds| whole_count(milliseconds, "limit.moveTimeMs"))
      .transpose()?;
    chessdown::Limit::new(depth, nodes, move_time).map_err(|refused| invalid(refused.to_string()))
  }
}

/// What an engine is set to before it searches. Anything left out is as Stockfish starts:
/// one thread, a table of 16 megabytes, one line, no odds, and its full strength.
///
/// `UCI_Chess960` is always turned on and is no option here: without it an engine writes a
/// castle as the king moving two squares, which is no move in this library.
#[napi(object, object_to_js = false)]
pub struct EngineOptions {
  /// How many threads search. With more than one, two searches of a position need not agree.
  pub threads: Option<f64>,
  /// The size of the engine's table of positions, in megabytes.
  pub hash_mb: Option<f64>,
  /// How many lines of play the engine reports, its best first.
  pub lines: Option<f64>,
  /// Whether the engine says how it expects the game to end, as well as a score.
  pub wdl: Option<bool>,
  /// How well the engine plays, from 0 to 20, which is its best.
  pub skill_level: Option<f64>,
  /// A rating the engine is held to. Left out, it plays as well as its skill level allows.
  pub elo: Option<f64>,
  /// Where endgame tablebases are, for an engine that reads them. Left out or empty, none.
  pub tablebases: Option<String>,
}

impl EngineOptions {
  /// The options as the library has them, with what was left out as the engine starts.
  /// Thrown for a number that is no whole number.
  pub fn read(self) -> Result<chessdown::EngineOptions> {
    let starts = chessdown::EngineOptions::default();
    let count = |value: Option<f64>, name: &str, most: u32| {
      value.map(|value| whole(value, name, 0, most)).transpose()
    };
    let skill_level = count(self.skill_level, "options.skillLevel", u32::from(u8::MAX))?
      .and_then(|level| u8::try_from(level).ok());
    Ok(chessdown::EngineOptions {
      threads: count(self.threads, "options.threads", u32::MAX)?.unwrap_or(starts.threads),
      hash_mb: count(self.hash_mb, "options.hashMb", u32::MAX)?.unwrap_or(starts.hash_mb),
      lines: count(self.lines, "options.lines", u32::MAX)?.unwrap_or(starts.lines),
      wdl: self.wdl.unwrap_or(starts.wdl),
      skill_level: skill_level.unwrap_or(starts.skill_level),
      elo: count(self.elo, "options.elo", u32::MAX)?,
      tablebases: self.tablebases.filter(|path| !path.is_empty()),
    })
  }
}

/// What is asked of an engine: what it finds in one position of a game.
#[napi(object, object_to_js = false)]
pub struct Ask {
  /// The caller's name for the game. It comes back with the answer, and an engine is told
  /// of a new game when it is not the name of the game before.
  pub game_id: String,
  /// Which position: the one after so many moves. Left out, the one the game has reached.
  pub ply: Option<f64>,
  /// How far the engine is to search.
  pub limit: Limit,
  /// What the engine is to be set to for this search. Left out, as it starts.
  pub options: Option<EngineOptions>,
  /// Whether the engine is to forget what it has searched before. Two searches of a
  /// position need not agree otherwise, even to the same depth.
  pub fresh: Option<bool>,
}

/// What is asked, as the library takes it, with the game still to be named.
pub struct AskRead {
  game_id: String,
  ply: Option<usize>,
  limit: chessdown::Limit,
  options: chessdown::EngineOptions,
  fresh: bool,
}

impl Ask {
  /// What is asked, as the library takes it. Thrown for a number that is no whole number,
  /// and for a limit that would end no search.
  pub fn read(self) -> Result<AskRead> {
    let ply = self
      .ply
      .map(|ply| whole(ply, "ply", 0, u32::MAX))
      .transpose()?
      .map(usize::try_from)
      .transpose()
      .map_err(|_| invalid("ply is larger than this machine can count"))?;
    let options = match self.options {
      Some(options) => options.read()?,
      None => chessdown::EngineOptions::default(),
    };
    Ok(AskRead {
      game_id: self.game_id,
      ply,
      limit: self.limit.read()?,
      options,
      fresh: self.fresh.unwrap_or(false),
    })
  }
}

impl AskRead {
  /// The request, of a game.
  pub fn request<'a>(&'a self, game: &'a chessdown::Game) -> chessdown::Request<'a> {
    chessdown::Request {
      game_id: &self.game_id,
      game,
      ply: self.ply,
      limit: self.limit,
      options: self.options.clone(),
      fresh: self.fresh,
    }
  }
}

// ── What a session answers with ─────────────────────────────────────────────────────────────

/// What a request was about, as it was when it was asked. It comes with everything a
/// session says of the request, so that an answer is never taken for one about a game that
/// has moved on: `gameId` and `revision` are those of a game's snapshot.
#[napi(object, object_from_js = false)]
pub struct Asked {
  /// The caller's name for the game.
  pub game_id: String,
  /// The game's revision when it was asked.
  pub revision: u32,
  /// How many moves led to the position.
  pub ply: u32,
  /// The position.
  pub fen: String,
}

impl From<&chessdown::Asked> for Asked {
  fn from(asked: &chessdown::Asked) -> Self {
    Asked {
      game_id: asked.game_id.clone(),
      revision: asked.revision,
      ply: crate::types::count(asked.ply),
      fen: asked.position.to_string(),
    }
  }
}

/// Whether a score is the search's own, or only a bound on it: at least so much for White,
/// or at most.
#[napi(string_enum = "lowercase")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreBound {
  Exact,
  Lower,
  Upper,
}

impl From<chessdown::ScoreBound> for ScoreBound {
  fn from(bound: chessdown::ScoreBound) -> Self {
    match bound {
      chessdown::ScoreBound::Exact => ScoreBound::Exact,
      chessdown::ScoreBound::Lower => ScoreBound::Lower,
      chessdown::ScoreBound::Upper => ScoreBound::Upper,
    }
  }
}

/// How a position stands, from White's side.
#[napi(discriminant_case = "camelCase", object_from_js = false)]
pub enum Evaluation {
  /// In hundredths of a pawn. More than nought is good for White, less is good for Black.
  Centipawns { value: i32 },
  /// A forced mate: who mates, and in how many of their own moves. No moves is a position
  /// in which the other side is mated already.
  Mate { winner: Color, moves: u32 },
}

impl From<chessdown::Evaluation> for Evaluation {
  fn from(evaluation: chessdown::Evaluation) -> Self {
    match evaluation {
      chessdown::Evaluation::Centipawns(value) => Evaluation::Centipawns { value },
      chessdown::Evaluation::Mate { winner, moves } => Evaluation::Mate {
        winner: winner.into(),
        moves,
      },
    }
  }
}

/// How an engine expects a game to end, in thousandths.
#[napi(object, object_from_js = false)]
pub struct Odds {
  /// That White wins.
  pub white: u32,
  pub draw: u32,
  /// That Black wins.
  pub black: u32,
}

/// What an engine found in one position: how the position stands, the move the engine would
/// play, and the line of play it expects.
#[napi(object, object_from_js = false, use_nullable = true)]
pub struct Analysis {
  /// How many plies deep the search went. For what was found, this is how deep it got, and
  /// is how a search that reached the depth it was asked for is told from one cut short.
  pub depth: Option<u32>,
  /// The deepest it looked along any one line.
  pub selective_depth: Option<u32>,
  pub evaluation: Option<Evaluation>,
  /// Whether the evaluation is the search's own or only a bound on it.
  pub bound: ScoreBound,
  pub odds: Option<Odds>,
  /// How many positions the search looked at.
  pub nodes: Option<f64>,
  pub nodes_per_second: Option<f64>,
  /// How full the engine's table of positions was, in thousandths.
  pub hash_full: Option<u32>,
  /// How many positions were found in endgame tablebases.
  pub tablebase_hits: Option<f64>,
  /// How long the search ran, in milliseconds.
  pub elapsed_ms: Option<f64>,
  /// The move the engine would play, once the search has ended. It need not be the first
  /// move of `line`: an engine held below its strength reports the line it thinks best and
  /// then plays another move on purpose.
  pub best: Option<Described>,
  /// The line of play the engine expects, as far as each move can be played. Where a line
  /// stops being legal this stops with it, and is shorter than `lineUci`.
  pub line: Vec<Described>,
  /// The same line as the engine wrote it, whole.
  pub line_uci: Vec<String>,
}

impl From<&chessdown::Analysis> for Analysis {
  fn from(analysis: &chessdown::Analysis) -> Self {
    Analysis {
      depth: analysis.depth,
      selective_depth: analysis.selective_depth,
      evaluation: analysis.evaluation.map(Into::into),
      bound: analysis.bound.into(),
      odds: analysis.odds.map(|odds| Odds {
        white: odds.white.into(),
        draw: odds.draw.into(),
        black: odds.black.into(),
      }),
      nodes: analysis.nodes.map(number),
      nodes_per_second: analysis.nodes_per_second.map(number),
      hash_full: analysis.hash_full.map(Into::into),
      tablebase_hits: analysis.tablebase_hits.map(number),
      elapsed_ms: analysis.elapsed_ms.map(number),
      best: analysis.best.as_ref().map(Described::from),
      line: analysis.line.iter().map(Described::from).collect(),
      line_uci: analysis.line_uci.iter().map(ToString::to_string).collect(),
    }
  }
}

/// What kind of thing an option of an engine is, and what the engine says of its values. A
/// part the engine left out, or wrote as something it is not, is `null`.
#[napi(discriminant_case = "camelCase", use_nullable = true)]
#[derive(Debug, Clone)]
pub enum OfferedKind {
  /// On or off.
  Check { default: Option<bool> },
  /// A whole number from `min` to `max`.
  Spin {
    default: Option<i64>,
    min: Option<i64>,
    max: Option<i64>,
  },
  /// One of several texts.
  Combo {
    default: Option<String>,
    choices: Vec<String>,
  },
  /// Something to have the engine do, with no value.
  Button,
  /// Any text.
  Text { default: Option<String> },
}

/// One thing an engine says it can be set to.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct OfferedOption {
  /// The option's name as the engine wrote it, which may be of several words.
  pub name: String,
  pub kind: OfferedKind,
}

impl From<&chessdown::OfferedOption> for OfferedOption {
  fn from(offered: &chessdown::OfferedOption) -> Self {
    let kind = match &offered.kind {
      chessdown::OfferedKind::Check { default } => OfferedKind::Check { default: *default },
      chessdown::OfferedKind::Spin { default, min, max } => OfferedKind::Spin {
        default: *default,
        min: *min,
        max: *max,
      },
      chessdown::OfferedKind::Combo { default, choices } => OfferedKind::Combo {
        default: default.clone(),
        choices: choices.clone(),
      },
      chessdown::OfferedKind::Button => OfferedKind::Button,
      chessdown::OfferedKind::Text { default } => OfferedKind::Text {
        default: default.clone(),
      },
    };
    OfferedOption {
      name: offered.name.clone(),
      kind,
    }
  }
}

impl From<OfferedOption> for chessdown::OfferedOption {
  fn from(offered: OfferedOption) -> Self {
    let kind = match offered.kind {
      OfferedKind::Check { default } => chessdown::OfferedKind::Check { default },
      OfferedKind::Spin { default, min, max } => chessdown::OfferedKind::Spin { default, min, max },
      OfferedKind::Combo { default, choices } => chessdown::OfferedKind::Combo { default, choices },
      OfferedKind::Button => chessdown::OfferedKind::Button,
      OfferedKind::Text { default } => chessdown::OfferedKind::Text { default },
    };
    chessdown::OfferedOption {
      name: offered.name,
      kind,
    }
  }
}

/// Why an engine cannot be set as it was asked to be, by what it says it can be set to.
#[napi(
  discriminant_case = "camelCase",
  object_from_js = false,
  use_nullable = true
)]
pub enum Unsupported {
  /// The engine has no such option, or has one of that name that is another kind of thing.
  NotOffered { option: String },
  /// The engine has the option and does not take this value for it. An end of the range
  /// the engine did not give is `null`.
  OutOfRange {
    option: String,
    value: i64,
    min: Option<i64>,
    max: Option<i64>,
  },
}

impl From<chessdown::OptionError> for Unsupported {
  fn from(refused: chessdown::OptionError) -> Self {
    match refused {
      chessdown::OptionError::NotOffered { option } => Unsupported::NotOffered { option },
      chessdown::OptionError::OutOfRange {
        option,
        value,
        min,
        max,
      } => Unsupported::OutOfRange {
        option,
        value,
        min,
        max,
      },
    }
  }
}

/// Why a request has no answer.
#[napi(
  discriminant_case = "camelCase",
  object_from_js = false,
  use_nullable = true
)]
pub enum Failure {
  /// The engine is gone, with what was said of it: that its program ended, or that it
  /// stopped answering.
  Gone { reason: String },
  /// The engine named no move for a position that has one.
  NoMove,
  /// What the engine wrote in a move's place is no move.
  NotAMove,
  /// The engine's move cannot be played in the position it was asked about.
  Illegal { uci: String },
  /// The engine has no such option, or has one of that name that is another kind of thing.
  /// It was sent nothing of the request.
  NotOffered { option: String },
  /// The engine has the option and does not take this value for it. It was sent nothing of
  /// the request.
  OutOfRange {
    option: String,
    value: i64,
    min: Option<i64>,
    max: Option<i64>,
  },
}

impl From<&chessdown::Failure> for Failure {
  fn from(failure: &chessdown::Failure) -> Self {
    match failure {
      chessdown::Failure::Gone(reason) => Failure::Gone {
        reason: reason.clone(),
      },
      chessdown::Failure::NoMove => Failure::NoMove,
      chessdown::Failure::NotAMove(_) => Failure::NotAMove,
      chessdown::Failure::Illegal(best) => Failure::Illegal {
        uci: best.to_string(),
      },
      chessdown::Failure::Unsupported(chessdown::OptionError::NotOffered { option }) => {
        Failure::NotOffered {
          option: option.clone(),
        }
      }
      chessdown::Failure::Unsupported(chessdown::OptionError::OutOfRange {
        option,
        value,
        min,
        max,
      }) => Failure::OutOfRange {
        option: option.clone(),
        value: *value,
        min: *min,
        max: *max,
      },
    }
  }
}

/// The answer to a request.
// One of these is made, turned into a JS object and dropped, so the room the larger shape
// takes costs nothing that a box would save.
#[napi(
  discriminant_case = "camelCase",
  object_from_js = false,
  use_nullable = true
)]
#[allow(clippy::large_enum_variant)]
pub enum Answer {
  /// What the engine found: its best line as it stood when the search ended, with the move
  /// it chose. `engine` is what the engine calls itself, with its version.
  Found {
    engine: Option<String>,
    analysis: Analysis,
  },
  /// The game is over, and the engine was not asked. `evaluation` is how a position stands
  /// in which nothing is left to play: mate in no moves for the winner, and level for a
  /// draw.
  Over {
    status: Status,
    evaluation: Evaluation,
  },
  /// The request was taken back before it was answered.
  Cancelled,
  /// No answer is coming. `failure` says why, and `message` says the same in words.
  Failed { failure: Failure, message: String },
}

impl From<&chessdown::Answer> for Answer {
  fn from(answer: &chessdown::Answer) -> Self {
    match answer {
      chessdown::Answer::Found { engine, analysis } => Answer::Found {
        engine: engine.clone(),
        analysis: analysis.into(),
      },
      chessdown::Answer::Over { status, evaluation } => Answer::Over {
        status: (*status).into(),
        evaluation: (*evaluation).into(),
      },
      chessdown::Answer::Cancelled => Answer::Cancelled,
      chessdown::Answer::Failed(failure) => Answer::Failed {
        failure: failure.into(),
        message: failure.to_string(),
      },
    }
  }
}

/// What a session answers with: a line for the engine, or something for the caller.
#[napi(
  discriminant_case = "camelCase",
  object_from_js = false,
  use_nullable = true
)]
#[allow(clippy::large_enum_variant)]
pub enum SessionOutput {
  /// A line to send to the engine, as it is and with a line's end after it.
  Send { line: String },
  /// The engine has said who it is and what it can be set to, and can be asked. A name or
  /// an author is `null` when the engine gave none.
  Named {
    name: Option<String>,
    author: Option<String>,
    options: Vec<OfferedOption>,
  },
  /// How a search stands: one line the engine wrote of it that has a score. `rank` is which
  /// of the engine's lines it is when it is asked for several, its best being 1. The line
  /// has no best move yet, since the engine names its move when the search ends.
  Progress {
    request: u32,
    asked: Asked,
    rank: u32,
    analysis: Analysis,
  },
  /// A request has its answer. One comes for every request, and one only.
  Answered {
    request: u32,
    asked: Asked,
    answer: Answer,
  },
}

impl From<&chessdown::SessionOutput> for SessionOutput {
  fn from(output: &chessdown::SessionOutput) -> Self {
    match output {
      chessdown::SessionOutput::Send(line) => SessionOutput::Send { line: line.clone() },
      chessdown::SessionOutput::Named {
        name,
        author,
        options,
      } => SessionOutput::Named {
        name: name.clone(),
        author: author.clone(),
        options: options.iter().map(OfferedOption::from).collect(),
      },
      chessdown::SessionOutput::Progress {
        request,
        asked,
        rank,
        analysis,
      } => SessionOutput::Progress {
        request: (*request).into(),
        asked: asked.into(),
        rank: *rank,
        analysis: analysis.into(),
      },
      chessdown::SessionOutput::Answered {
        request,
        asked,
        answer,
      } => SessionOutput::Answered {
        request: (*request).into(),
        asked: asked.into(),
        answer: answer.into(),
      },
    }
  }
}

/// What a session answered with, as it crosses.
pub fn outputs(outputs: &[chessdown::SessionOutput]) -> Vec<SessionOutput> {
  outputs.iter().map(SessionOutput::from).collect()
}

/// A request a session has taken: the number it gave the request, and what to do about it
/// now. That is lines to send, when the engine can be told at once, and the answer itself
/// for a game that is over, an engine that is gone, or one that cannot be set as asked.
#[napi(object, object_from_js = false)]
pub struct Accepted {
  /// The request's number, which comes with everything the session says of it. A session
  /// numbers its requests from 1.
  pub request: u32,
  pub outputs: Vec<SessionOutput>,
}
