//! What an engine found in a position, told in the game's own terms and from White's side.
//!
//! An engine's line gives its score for the side to move, and its line of play as bare
//! squares. Read against the position it was asked about, the score becomes White's, whoever
//! was to move, and each move of the line is told in full: its notation, what it took, where
//! a castle's rook went, and the position after it.

use crate::described::Described;
use crate::error::IllegalMove;
use crate::moves::Move;
use crate::piece::Color;
use crate::position::Position;
use crate::uci::{Info, Score, ScoreBound};

/// How a position stands, from White's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Evaluation {
  /// In hundredths of a pawn. More than zero is good for White, less is good for Black.
  Centipawns(i32),
  /// A forced mate: who mates, and in how many of their own moves. Zero moves is a position
  /// in which the other side is mated already.
  Mate { winner: Color, moves: u32 },
}

impl Evaluation {
  /// An engine's score, which is for the side to move, as White has it.
  fn of(score: Score, turn: Color) -> Evaluation {
    match score {
      Score::Centipawns(cp) => Evaluation::Centipawns(match turn {
        Color::White => cp,
        Color::Black => cp.saturating_neg(),
      }),
      // More than zero is the side to move mating. Zero and less is that side mated: in so
      // many moves, or already.
      Score::Mate(moves) => Evaluation::Mate {
        winner: if moves > 0 { turn } else { !turn },
        moves: moves.unsigned_abs(),
      },
    }
  }
}

/// How an engine expects a game to end, in thousandths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Odds {
  /// That White wins.
  pub white: u16,
  pub draw: u16,
  /// That Black wins.
  pub black: u16,
}

/// What an engine found in one position: how the position stands, the move the engine would
/// play, and the line of play it expects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
  /// How many plies deep the search went.
  pub depth: Option<u32>,
  /// The deepest it looked along any one line.
  pub selective_depth: Option<u32>,
  pub evaluation: Option<Evaluation>,
  /// Whether the evaluation is the search's own or only a bound on it: at least so much for
  /// White, or at most.
  pub bound: ScoreBound,
  pub odds: Option<Odds>,
  /// How many positions the search looked at.
  pub nodes: Option<u64>,
  pub nodes_per_second: Option<u64>,
  /// How full the engine's table of positions was, in thousandths.
  pub hash_full: Option<u16>,
  /// How many positions were found in endgame tablebases.
  pub tablebase_hits: Option<u64>,
  /// How long the search ran, in milliseconds.
  pub elapsed_ms: Option<u64>,
  /// The move the engine would play, when it has one. It need not be the first move of
  /// `line`: an engine held below its strength reports the line it thinks best and then
  /// plays another move on purpose.
  pub best: Option<Described>,
  /// The line of play the engine expects, as far as each move can be played. An engine's
  /// line is nearly always legal to its end. Where it is not, this stops at the last move
  /// that was, and is shorter than `line_uci`.
  pub line: Vec<Described>,
  /// The same line as the engine wrote it, whole.
  pub line_uci: Vec<Move>,
}

impl Analysis {
  /// What an engine found, from one of its `info` lines and the move it chose, read against
  /// the position it was asked about.
  ///
  /// A best move the position does not allow is refused. It is an answer about some other
  /// position, and nothing else in it can be trusted of this one.
  pub fn new(
    position: &Position,
    info: &Info,
    best: Option<Move>,
  ) -> Result<Analysis, IllegalMove> {
    let turn = position.turn();
    Ok(Analysis {
      depth: info.depth,
      selective_depth: info.selective_depth,
      evaluation: info.score.map(|score| Evaluation::of(score, turn)),
      // A score that is at least so much for Black is at most so much for White.
      bound: match (turn, info.bound) {
        (Color::Black, ScoreBound::Lower) => ScoreBound::Upper,
        (Color::Black, ScoreBound::Upper) => ScoreBound::Lower,
        (_, bound) => bound,
      },
      odds: info.wdl.map(|wdl| match turn {
        Color::White => Odds {
          white: wdl.win,
          draw: wdl.draw,
          black: wdl.loss,
        },
        Color::Black => Odds {
          white: wdl.loss,
          draw: wdl.draw,
          black: wdl.win,
        },
      }),
      nodes: info.nodes,
      nodes_per_second: info.nodes_per_second,
      hash_full: info.hash_full,
      tablebase_hits: info.tablebase_hits,
      elapsed_ms: info.elapsed_ms,
      best: best.map(|mv| position.describe(mv)).transpose()?,
      line: position.described_line(&info.pv),
      line_uci: info.pv.clone(),
    })
  }
}

#[cfg(test)]
mod tests;
