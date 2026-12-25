//! The lines a chess engine is told and the lines it writes back.
//!
//! An engine such as Stockfish is talked to in lines of text, by the protocol called UCI. This
//! is both halves of that as text: what to send for a game, a limit and a set of options, and
//! what a line the engine wrote says. Nothing here starts an engine or waits on one, so it is
//! the same on every target.
//!
//! A game is told from its start with every move that stands, and never as the position it
//! has reached. The engine then knows what the game knows: how often a position has stood,
//! and how long since a pawn moved.
//!
//! The reader is forgiving, as the readers of SAN and PGN are. A word it does not know is
//! passed over, a number that is no number is left out, and no line makes it fail: a line it
//! has no use for is [`EngineLine::Other`]. An engine writes much that only an engine's author
//! needs.
//!
//! What a line says is from the side to move, as the engine has it. Turning a score to
//! White's side, and a line of moves into moves told in full, takes the position, which a
//! line alone does not have.

use std::fmt::{self, Write as _};
use std::iter::Peekable;
use std::str::FromStr;

use crate::described::Described;
use crate::error::{LimitError, OptionError, ParseMoveError};
use crate::game::Game;
use crate::moves::Move;
use crate::position::Position;

/// How far a search goes before it ends by itself: so many plies deep, so many positions
/// looked at, so many milliseconds, or more than one of these. With several, the search ends
/// at the first it reaches, so a depth can be asked for with a time it may not outlast.
///
/// A depth and a count of nodes give the same answer again from the same build of an engine,
/// on one thread and with its table of positions cleared. A time does not: it depends on how
/// fast the machine is that day. How deep a search got is in what it found, and is how one
/// that reached its depth is told from one that ran out of time first.
///
/// There is always at least one limit, and none of them is nought. An engine sent a search
/// with no limit, or with a limit of nothing, searches until it is told to stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limit {
  depth: Option<u32>,
  nodes: Option<u64>,
  move_time: Option<u64>,
}

impl Limit {
  /// A limit of a depth in plies, a count of nodes and a time in milliseconds, each where
  /// one is given. Refused when none is, and when any is nought.
  pub fn new(
    depth: Option<u32>,
    nodes: Option<u64>,
    move_time_ms: Option<u64>,
  ) -> Result<Limit, LimitError> {
    if depth == Some(0) || nodes == Some(0) || move_time_ms == Some(0) {
      Err(LimitError::Zero)
    } else if depth.is_none() && nodes.is_none() && move_time_ms.is_none() {
      Err(LimitError::NoLimit)
    } else {
      Ok(Limit {
        depth,
        nodes,
        move_time: move_time_ms,
      })
    }
  }

  /// The line that starts a search with this limit: `go`, and then each part of it there
  /// is, always in the one order.
  pub fn go(self) -> String {
    let mut line = "go".to_owned();
    // Writing to a string does not fail.
    if let Some(plies) = self.depth {
      let _ = write!(line, " depth {plies}");
    }
    if let Some(nodes) = self.nodes {
      let _ = write!(line, " nodes {nodes}");
    }
    if let Some(milliseconds) = self.move_time {
      let _ = write!(line, " movetime {milliseconds}");
    }
    line
  }
}

/// What an engine is set to before it searches.
///
/// The names are Stockfish's, and so is what each starts as: [`EngineOptions::default`] is an
/// engine nobody has set. What an engine takes is the engine's to say. Its own `option` lines
/// give the range of each, and one built for a single thread takes no more than one.
/// [`EngineOptions::fit`] holds these against what an engine said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineOptions {
  /// How many threads search. With more than one, two searches of a position need not agree.
  pub threads: u32,
  /// The size of the engine's table of positions, in megabytes.
  pub hash_mb: u32,
  /// How many lines of play the engine reports, its best first.
  pub lines: u32,
  /// Whether the engine says how it expects the game to end, as well as a score.
  pub wdl: bool,
  /// How well the engine plays, from 0 to 20, which is its best.
  pub skill_level: u8,
  /// A rating the engine is held to. `None` lets it play as well as its skill level allows.
  pub elo: Option<u32>,
  /// Where endgame tablebases are, for an engine that reads them.
  pub tablebases: Option<String>,
}

impl Default for EngineOptions {
  fn default() -> EngineOptions {
    EngineOptions {
      threads: 1,
      hash_mb: 16,
      lines: 1,
      wdl: false,
      skill_level: 20,
      elo: None,
      tablebases: None,
    }
  }
}

impl EngineOptions {
  /// The lines that set an engine to these options, in one fixed order.
  ///
  /// Every option is written every time, so that what the engine is set to is what these say
  /// and owes nothing to what it was set to before. `UCI_Chess960` is always turned on, and
  /// is no option here: with it off an engine writes a castle as the king moving two squares,
  /// which is no move in this library. With it on a castle is the king's square and then its
  /// rook's, for ordinary chess as for any other start.
  pub fn commands(&self) -> Vec<String> {
    self
      .settings()
      .into_iter()
      .map(|(name, setting)| format!("setoption name {name} value {setting}"))
      .collect()
  }

  /// Whether an engine can be set to these, by what it said it can be set to. Every option
  /// [`EngineOptions::commands`] writes has to be one the engine offers, as the kind of
  /// thing it is here, and a number has to be within the range the engine gave. The first
  /// that is not, in the order they are written, is the error.
  ///
  /// An engine says nothing when it is sent a value it does not take, so nothing but this
  /// would notice. And since `UCI_Chess960` is among what is written, no options fit an
  /// engine that does not play Chess960.
  pub fn fit(&self, offered: &[OfferedOption]) -> Result<(), OptionError> {
    self.settings().into_iter().try_for_each(|(name, setting)| {
      let not_offered = || OptionError::NotOffered {
        option: name.to_owned(),
      };
      // An option's name means the same to an engine in capitals or without.
      let kind = offered
        .iter()
        .find(|offered| offered.name.eq_ignore_ascii_case(name))
        .map(|offered| &offered.kind)
        .ok_or_else(not_offered)?;
      match (setting, kind) {
        (Setting::Check(_), OfferedKind::Check { .. })
        | (Setting::Text(_), OfferedKind::Text { .. }) => Ok(()),
        (Setting::Spin(value), OfferedKind::Spin { min, max, .. }) => {
          let within = min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max);
          within.then_some(()).ok_or_else(|| OptionError::OutOfRange {
            option: name.to_owned(),
            value,
            min: *min,
            max: *max,
          })
        }
        _ => Err(not_offered()),
      }
    })
  }

  /// Each option these set and what to, in the one order they are written.
  fn settings(&self) -> Vec<(&'static str, Setting<'_>)> {
    let mut settings = vec![
      ("UCI_Chess960", Setting::Check(true)),
      ("Threads", Setting::Spin(self.threads.into())),
      ("Hash", Setting::Spin(self.hash_mb.into())),
      ("MultiPV", Setting::Spin(self.lines.into())),
      ("UCI_ShowWDL", Setting::Check(self.wdl)),
      ("Skill Level", Setting::Spin(self.skill_level.into())),
      ("UCI_LimitStrength", Setting::Check(self.elo.is_some())),
    ];
    settings.extend(self.elo.map(|elo| ("UCI_Elo", Setting::Spin(elo.into()))));
    let tablebases = self.tablebases.as_deref();
    settings.extend(tablebases.map(|path| ("SyzygyPath", Setting::Text(path))));
    settings
  }
}

/// What one option is set to.
#[derive(Debug, Clone, Copy)]
enum Setting<'a> {
  Check(bool),
  Spin(i64),
  Text(&'a str),
}

impl fmt::Display for Setting<'_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Setting::Check(on) => on.fmt(f),
      Setting::Spin(number) => number.fmt(f),
      Setting::Text(text) => text.fmt(f),
    }
  }
}

/// One thing an engine says it can be set to, from an `option` line of its greeting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedOption {
  /// The option's name as the engine wrote it, which may be of several words.
  pub name: String,
  pub kind: OfferedKind,
}

/// What kind of thing an option is, and what the engine says of its values. A part the
/// engine left out, or wrote as something it is not, is `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OfferedKind {
  /// `check`: on or off.
  Check { default: Option<bool> },
  /// `spin`: a whole number from `min` to `max`.
  Spin {
    default: Option<i64>,
    min: Option<i64>,
    max: Option<i64>,
  },
  /// `combo`: one of several texts.
  Combo {
    default: Option<String>,
    choices: Vec<String>,
  },
  /// `button`: something to have the engine do, with no value.
  Button,
  /// `string`: any text. An empty one is the empty text, however the engine wrote it.
  Text { default: Option<String> },
}

impl OfferedOption {
  /// Reads the words after `option`. `None` when they name no option or no kind of one.
  fn read<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<OfferedOption> {
    if words.next() != Some("name") {
      return None;
    }
    // The name runs to the word `type`, and the kind is the word after it.
    let name: Vec<&str> = words.by_ref().take_while(|word| *word != "type").collect();
    let kind = words.next()?;
    let rest: Vec<&str> = words.collect();
    let after = |key: &str| {
      let at = rest.iter().position(|word| *word == key)?;
      rest.get(at + 1).copied()
    };
    let kind = match kind {
      "check" => OfferedKind::Check {
        default: after("default").and_then(|word| word.parse().ok()),
      },
      "spin" => {
        let number = |key| after(key).and_then(|word| word.parse().ok());
        OfferedKind::Spin {
          default: number("default"),
          min: number("min"),
          max: number("max"),
        }
      }
      "combo" => {
        let (default, choices) = values(&rest);
        OfferedKind::Combo { default, choices }
      }
      "button" => OfferedKind::Button,
      // A text runs to the end of the line, whatever words are in it.
      "string" => OfferedKind::Text {
        default: rest
          .iter()
          .position(|word| *word == "default")
          .map(|at| rest.get(at + 1..).unwrap_or_default().join(" "))
          .map(|text| {
            if text == "<empty>" {
              String::new()
            } else {
              text
            }
          }),
      },
      _ => return None,
    };
    (!name.is_empty()).then(|| OfferedOption {
      name: name.join(" "),
      kind,
    })
  }
}

/// The values of a `combo`: what follows `default`, and what follows each `var`. Each runs
/// to the next of those two words, since a value may be of several.
fn values(rest: &[&str]) -> (Option<String>, Vec<String>) {
  let marks: Vec<usize> = rest
    .iter()
    .enumerate()
    .filter(|(_, word)| matches!(**word, "default" | "var"))
    .map(|(at, _)| at)
    .collect();
  let ends = marks.iter().skip(1).copied().chain([rest.len()]);
  let mut default = None;
  let mut choices = Vec::new();
  for (at, end) in marks.iter().copied().zip(ends) {
    let value = rest.get(at + 1..end).unwrap_or_default().join(" ");
    if rest.get(at) == Some(&"var") {
      choices.push(value);
    } else {
      default.get_or_insert(value);
    }
  }
  (default, choices)
}

impl Game {
  /// The game as an engine is told it: where it started, and every move that stands.
  pub fn uci_position(&self) -> String {
    position_line(self.start(), self.moves())
  }

  /// The game as it was after so many moves, as an engine is told it: from the start at 0 to
  /// the position the game has reached. A move that was taken back is not told.
  pub fn uci_position_at(&self, ply: usize) -> Option<String> {
    self
      .moves()
      .get(..ply)
      .map(|moves| position_line(self.start(), moves))
  }
}

/// The line that tells an engine a start and the moves played from it.
fn position_line(start: &Position, moves: &[Described]) -> String {
  let mut line = format!("position fen {start}");
  for (index, played) in moves.iter().enumerate() {
    line.push_str(if index == 0 { " moves " } else { " " });
    // Writing to a string does not fail.
    let _ = write!(line, "{}", played.mv);
  }
  line
}

/// One line an engine wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineLine {
  /// `id name`: what the engine calls itself, with its version.
  Name(String),
  /// `id author`.
  Author(String),
  /// `uciok`: the engine has said all it has to say of itself.
  UciOk,
  /// `readyok`: the engine has done what it was told and can take the next thing.
  ReadyOk,
  /// `option`: one thing the engine can be set to. It says them all before `uciok`.
  Offered(OfferedOption),
  /// `info`: how a search stands.
  Info(Info),
  /// `bestmove`: the search has ended. One comes for every search, a stopped one included.
  BestMove {
    /// The move the engine would play. `Ok(None)` when it says there is none, which Stockfish
    /// writes as `(none)` for a side that is mated or stalemated, and the protocol as `0000`.
    /// `Err` when what it wrote in a move's place is neither.
    best: Result<Option<Move>, ParseMoveError>,
    /// The reply the engine expects, when it gives one.
    ponder: Option<Move>,
  },
  /// A line this reader keeps nothing of: a remark in words, an empty line, or text that is
  /// no line of the protocol.
  Other,
}

/// A score as the engine gives it, for the side to move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Score {
  /// In hundredths of a pawn. More than zero is good for the side to move.
  Centipawns(i32),
  /// A forced mate, in moves and not in plies. More than zero is the side to move mating,
  /// less is it being mated, and zero is a side that is mated already.
  Mate(i32),
}

/// Whether a score is the search's own, or only a bound on it. While a search is still
/// narrowing in, an engine may say no more than that the score is at least, or at most, so
/// much.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ScoreBound {
  #[default]
  Exact,
  /// The score is at least this.
  Lower,
  /// The score is at most this.
  Upper,
}

/// How the engine expects the game to end, in thousandths, for the side to move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Wdl {
  pub win: u16,
  pub draw: u16,
  pub loss: u16,
}

/// How a search stands, as one `info` line has it. A field the line does not have is `None`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Info {
  /// How many plies deep the search has gone.
  pub depth: Option<u32>,
  /// The deepest it has looked along any one line.
  pub selective_depth: Option<u32>,
  /// Which line this is, from 1, when the engine is asked for more than its best.
  pub multipv: Option<u32>,
  pub score: Option<Score>,
  /// Whether the score is only a bound. `Exact` when the line has no score.
  pub bound: ScoreBound,
  pub wdl: Option<Wdl>,
  /// How many positions the search has looked at.
  pub nodes: Option<u64>,
  pub nodes_per_second: Option<u64>,
  /// How full the engine's table of positions is, in thousandths.
  pub hash_full: Option<u16>,
  /// How many positions were found in endgame tablebases.
  pub tablebase_hits: Option<u64>,
  /// How long the search has run, in milliseconds.
  pub elapsed_ms: Option<u64>,
  /// The line of play the engine expects, its own move first. Whether each move can be
  /// played is for the position to say.
  pub pv: Vec<Move>,
}

impl EngineLine {
  /// Reads one line. Every line is read as something: no text is an error.
  pub fn read(line: &str) -> EngineLine {
    let mut words = line.split_whitespace().peekable();
    match words.next() {
      Some("id") => match words.next() {
        Some("name") => EngineLine::Name(rest(words)),
        Some("author") => EngineLine::Author(rest(words)),
        _ => EngineLine::Other,
      },
      Some("uciok") => EngineLine::UciOk,
      Some("readyok") => EngineLine::ReadyOk,
      Some("option") => OfferedOption::read(words).map_or(EngineLine::Other, EngineLine::Offered),
      Some("info") => {
        let info = Info::read(words);
        // A line with nothing this reader keeps, such as the engine's remarks in words.
        if info == Info::default() {
          EngineLine::Other
        } else {
          EngineLine::Info(info)
        }
      }
      Some("bestmove") => {
        let best = match words.next() {
          Some("(none)" | "0000") => Ok(None),
          said => said.unwrap_or_default().parse().map(Some),
        };
        let ponder = match words.next() {
          Some("ponder") => words.next().and_then(|said| said.parse().ok()),
          _ => None,
        };
        EngineLine::BestMove { best, ponder }
      }
      _ => EngineLine::Other,
    }
  }
}

impl Info {
  /// Reads the words after `info`. A word that is no part of a field is passed over.
  fn read<'a>(mut words: Peekable<impl Iterator<Item = &'a str>>) -> Info {
    let mut info = Info::default();
    while let Some(word) = words.next() {
      match word {
        "depth" => info.depth = number(&mut words),
        "seldepth" => info.selective_depth = number(&mut words),
        "multipv" => info.multipv = number(&mut words),
        "score" => {
          info.score = match words.peek() {
            Some(&"cp") => {
              words.next();
              number(&mut words).map(Score::Centipawns)
            }
            Some(&"mate") => {
              words.next();
              number(&mut words).map(Score::Mate)
            }
            _ => None,
          }
        }
        "lowerbound" => info.bound = ScoreBound::Lower,
        "upperbound" => info.bound = ScoreBound::Upper,
        "wdl" => {
          // Three numbers or none: two of them say nothing.
          info.wdl = number(&mut words)
            .zip(number(&mut words))
            .zip(number(&mut words))
            .map(|((win, draw), loss)| Wdl { win, draw, loss });
        }
        "nodes" => info.nodes = number(&mut words),
        "nps" => info.nodes_per_second = number(&mut words),
        "hashfull" => info.hash_full = number(&mut words),
        "tbhits" => info.tablebase_hits = number(&mut words),
        "time" => info.elapsed_ms = number(&mut words),
        // The line of play runs to the end of the line. It is read as far as it is moves.
        "pv" => {
          info.pv = words.map_while(|word| word.parse().ok()).collect();
          break;
        }
        // The rest is the engine's own words.
        "string" => break,
        _ => {}
      }
    }
    info
  }
}

/// The number the next word is. A word that is no such number is left where it is, to be read
/// as whatever it turns out to be.
fn number<'a, T: FromStr>(words: &mut Peekable<impl Iterator<Item = &'a str>>) -> Option<T> {
  let number = words.peek()?.parse().ok()?;
  words.next();
  Some(number)
}

/// What is left of a line, with one space between its words.
fn rest<'a>(words: impl Iterator<Item = &'a str>) -> String {
  words.collect::<Vec<&str>>().join(" ")
}

#[cfg(test)]
mod tests;
