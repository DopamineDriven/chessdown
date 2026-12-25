//! The fixtures every runtime replays.
//!
//! The tests here play a list of scripted games and write down what each game is after every
//! command. What they write is committed in `chessdown-node/__test__/fixtures/`, and they fail
//! when a committed file is no longer what the scripts give. The binding, its WASI fallback,
//! the WASM package and the worker on a page read the same files, do what each line says, and
//! have to come to that line. So one list of games holds every runtime to the same rules.
//!
//! After a change that is meant, the files are written again with
//! `CHESSDOWN_WRITE_FIXTURES=1 cargo test -p chessdown fixtures`.

use std::fs;

use crate::analysis::{Analysis, Evaluation};
use crate::castling::Wing;
use crate::described::{Described, MoveKind};
use crate::error::{OptionError, PlayError};
use crate::game::{DrawReason, Game, Status, View};
use crate::moves::Move;
use crate::perft::perft;
use crate::pgn::PgnReader;
use crate::piece::{Color, Role};
use crate::position::Position;
use crate::session::{Answer, Asked, Failure, RequestId, Session, SessionOutput};
use crate::start::ScharnaglId;
use crate::testing::{Line, ScriptedAsk, conversations, fields};
use crate::uci::{OfferedKind, OfferedOption, ScoreBound};

const FOLDER: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/../chessdown-node/__test__/fixtures"
);

/// Set to have the files written and not checked.
const WRITE: &str = "CHESSDOWN_WRITE_FIXTURES";

const GAMES_HEADER: &str = "\
# Scripted games for every runtime to replay. Written by the tests of the chessdown crate:
# CHESSDOWN_WRITE_FIXTURES=1 cargo test -p chessdown fixtures
# and checked by the same tests without the variable. Not to be edited by hand.
#
# A line that begins `game` names the game that follows. Every other line is one command and
# what the game is after it, in fourteen fields with a tab between them:
#
#  1 command      start, fen, play, undo, redo or inspect
#  2 argument     the number of a start, a FEN, a move, the ply to look at, or -
#  3 outcome      start and fen: ok
#                 play: played, illegal, malformed or game-over
#                 undo and redo: done or nothing
#                 inspect: seen or nothing
#  4 revision     how many times the game has changed
#  5 start        the number of the game's start, or - when it is none of the 960
#  6 status       ongoing, checkmate and the winner, or draw and the reason
#  7 can undo     true or false
#  8 can redo     true or false
#  9 ply          how many moves were played to reach the position
# 10 fen          the position
# 11 check        whether the side to move is in check, true or false
# 12 repetitions  how often the position has stood, this time included
# 13 last move    the move that gave the position, or -: the move, its notation, the piece
#                 that moved, the piece it took or -, and its kind. A kind is normal,
#                 en-passant and the square of the pawn taken, or castle and the wing, where
#                 the king lands, where the rook stood and where the rook lands
# 14 legal moves  each as move:notation, in the order of the moves' text, or -
#
# Fields 9 to 14 are the position the game has reached. After an inspect that sees a position
# they are the position seen.
";

const STARTS_HEADER: &str = "\
# The 960 starts. Written and checked as games.tsv is. Not to be edited by hand.
#
# One line for each, in four fields with a tab between them: its number, its position, how
# many moves White has, and how many ways the first two moves can go.
";

const SESSIONS_HEADER: &str = "\
# Conversations with an engine for every runtime to replay. Written and checked as games.tsv
# is, from the conversations with Stockfish that stockfish.txt holds. Not to be edited by hand.
#
# A line that begins `session` names the conversation that follows, which is with one engine
# from its first line. After it each line is one of three, in fields with a tab between them.
#
# do     Something the caller does, as stockfish.txt has it after its `!`: start, ask and what
#        is asked, cancel and which ask of this conversation counted from 1, or gone and why.
# hear   A line the engine wrote, handed to the session.
# =      One thing that came of the `do` or the `hear` above it, in the order they came.
#
# What comes of a line is:
#
# asked     After an ask, and before anything else: the number the request was given.
# send      A line to send to the engine.
# named     The engine's name, its author, and what it can be set to with ` | ` between: each
#           a name, its kind, and what the kind has. A check has what it starts as. A spin has
#           what it starts as, its least and its most. A combo has what it starts as and its
#           choices with a `/` between. A text has what it starts as, or <empty>. A button
#           has nothing.
# progress  The request's number, what it was asked about in four fields, which of the
#           engine's lines this is, and what the line says in thirteen.
# answered  The request's number, what it was asked about in four fields, and the answer:
#           found, the engine's name and what it found in thirteen fields
#           over, what came of the game as games.tsv has it, and how its last position stands
#           cancelled
#           failed, why, and the same in words. Why is gone and the reason, no-move,
#           not-a-move, illegal and the move, not-offered and the option, or out-of-range and
#           the option, the value, its least and its most.
#
# What a request was asked about is the game's name, how many times the game had changed, how
# many moves led to the position, and the position.
#
# What a line says, or what was found:
#
#  1 depth            how many plies deep
#  2 selective depth  the deepest along any one line
#  3 evaluation       from White's side: cp and hundredths of a pawn, or mate, who mates and
#                     in how many moves
#  4 bound            exact, lower or upper
#  5 odds             thousandths that White wins, that it is drawn, that Black wins
#  6 nodes            positions looked at
#  7 nodes a second
#  8 hash             how full the engine's table is, in thousandths
#  9 tablebase hits
# 10 time             milliseconds
# 11 best move        the move the engine would play, as field 13 of games.tsv has a move
# 12 line             the line of play, each move as move:notation
# 13 line as written  the same as the engine wrote it
#
# Anything that is missing is -.
";

/// A game to play out: a start, and what is then done.
struct Script {
  name: &'static str,
  /// `start` and the number of a start, or `fen` and a FEN.
  start: &'static str,
  /// What is done, in order: `play` and one move or several, `undo`, `redo`, or `inspect` and
  /// a ply. After ` = ` comes what the step has to come to when that is not its plain success,
  /// and after ` > ` the status the game then has to have. Where a step plays several moves,
  /// both are said of the last.
  steps: &'static [&'static str],
}

const SCRIPTS: &[Script] = &[
  // The seven shapes of castle, each played, taken back and played again.
  Script {
    name: "castle-rook-only",
    start: "fen 4k3/8/8/8/8/8/8/6KR w H - 0 1",
    steps: &["play g1h1", "undo", "redo"],
  },
  Script {
    name: "castle-king-only",
    start: "fen 4k3/8/8/8/8/8/8/3RK3 w D - 0 1",
    steps: &["play e1d1", "undo", "redo"],
  },
  Script {
    name: "castle-king-and-rook-change-places",
    start: "fen 4k3/8/8/8/8/8/8/5KR1 w G - 0 1",
    steps: &["play f1g1", "undo", "redo"],
  },
  Script {
    name: "castle-king-and-rook-both-move",
    start: "fen 4k3/8/8/8/8/8/8/4K2R w H - 0 1",
    steps: &["play e1h1", "undo", "redo"],
  },
  Script {
    name: "castle-rook-lands-where-the-king-stood",
    start: "fen 4k3/8/8/8/8/8/8/5K1R w H - 0 1",
    steps: &["play f1h1", "undo", "redo"],
  },
  Script {
    name: "castle-king-crosses-the-rook",
    start: "fen k7/8/8/8/8/8/8/3KR3 w E - 0 1",
    steps: &["play d1e1", "undo", "redo"],
  },
  Script {
    name: "castle-king-lands-where-the-rook-stood",
    start: "fen 2r1k3/8/8/8/8/8/8/4K3 b c - 0 1",
    steps: &["play e8c8", "undo", "redo"],
  },
  // The right to castle: how it is lost, and when a castle is refused with the right held.
  Script {
    name: "a-rook-that-goes-home-brings-no-right-back",
    start: "fen 4k3/8/8/8/8/8/8/4K2R w H - 0 1",
    steps: &[
      "play h1h2 e8d8 h2h1 d8e8",
      "play e1h1 = illegal",
      "undo",
      "undo",
      "undo",
      "undo",
      "play e1h1",
    ],
  },
  Script {
    name: "a-capture-on-a-rooks-square-costs-both-sides-a-right",
    start: "fen r3k2r/8/8/8/8/8/8/R3K2R w HAha - 0 1",
    steps: &["play a1a8 e8e7 e1h1"],
  },
  Script {
    name: "no-castle-across-an-attacked-square",
    start: "fen 4k3/8/8/8/8/5r2/8/4K2R w H - 0 1",
    steps: &["play e1h1 = illegal", "play e1e2"],
  },
  Script {
    name: "no-castle-when-the-rook-shields-the-king",
    start: "fen 4k3/8/8/8/8/8/8/qRK5 w B - 0 1",
    steps: &["play c1b1 = illegal", "play b1a1"],
  },
  // The ways a game ends by itself.
  Script {
    name: "checkmate",
    start: "start 518",
    steps: &[
      "play f2f3 e7e5 g2g4 > ongoing",
      "play d8h4 > checkmate black",
      "play a2a3 = game-over",
      "play a2a9 = malformed",
      "undo > ongoing",
      "redo > checkmate black",
      "undo",
      "play d7d6 > ongoing",
    ],
  },
  Script {
    name: "stalemate",
    start: "fen 7k/8/6K1/8/8/8/8/5Q2 w - - 0 1",
    steps: &["play f1f7 > draw stalemate", "play h8g8 = game-over"],
  },
  Script {
    name: "insufficient-material",
    start: "fen 8/8/8/8/2k5/4p3/4K3/8 w - - 0 1",
    steps: &[
      "play e2e3 > draw insufficient-material",
      "play c4c5 = game-over",
    ],
  },
  Script {
    name: "a-lone-knight-cannot-mate",
    start: "fen 8/8/8/8/2k5/4p3/4K1N1/8 w - - 0 1",
    steps: &["play g2e3 > draw insufficient-material"],
  },
  Script {
    name: "bishops-on-squares-of-one-color-cannot-mate",
    start: "fen 8/8/4kb2/8/8/4K1B1/4p3/8 w - - 0 1",
    steps: &["play e3e2 > draw insufficient-material"],
  },
  Script {
    name: "bishops-on-squares-of-both-colors-can-mate",
    start: "fen 8/8/4kb2/8/8/4KB2/4p3/8 w - - 0 1",
    steps: &["play e3e2 > ongoing"],
  },
  Script {
    name: "fivefold-repetition",
    start: "start 518",
    steps: &[
      "play g1f3 g8f6 f3g1 f6g8",
      "play g1f3 g8f6 f3g1 f6g8",
      "play g1f3 g8f6 f3g1 f6g8",
      "play g1f3 g8f6 f3g1 > ongoing",
      "play f6g8 > draw fivefold-repetition",
      "play e2e4 = game-over",
      "undo > ongoing",
      "redo > draw fivefold-repetition",
    ],
  },
  Script {
    name: "a-position-with-other-rights-is-another-position",
    start: "fen rn2k2r/8/8/8/8/8/8/RN2K2R w KQkq - 0 1",
    steps: &[
      "play h1g1 h8g8 g1h1 g8h8",
      "play b1c3 b8c6 c3b1 c6b8",
      "play b1c3 b8c6 c3b1 c6b8 > ongoing",
    ],
  },
  Script {
    name: "seventy-five-moves",
    start: "fen 4k3/8/8/8/8/8/8/R3K3 w - - 148 100",
    steps: &[
      "play a1a2 > ongoing",
      "play e8d8 > draw seventy-five-moves",
      "play a2a3 = game-over",
    ],
  },
  Script {
    name: "a-mate-on-the-move-that-fills-the-count",
    start: "fen 6k1/5ppp/8/8/8/8/8/R3K3 w - - 149 100",
    steps: &["play a1a8 > checkmate white"],
  },
  // Pawns: what one becomes, and taking in passing.
  Script {
    name: "promotion",
    start: "fen 1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1",
    steps: &[
      "play a7a8 = illegal",
      "play a7a8k = malformed",
      "play a7b8q",
      "undo",
      "play a7a8n",
    ],
  },
  Script {
    name: "en-passant",
    start: "fen 4k3/8/8/8/3p4/8/4P3/4K3 w - - 0 1",
    steps: &["play e2e4 d4e3", "undo", "redo"],
  },
  Script {
    name: "no-en-passant-by-a-pinned-pawn",
    start: "fen 8/8/8/8/k2p3R/8/4P3/4K3 w - - 0 1",
    steps: &["play e2e4", "play d4e3 = illegal", "play d4d3"],
  },
  Script {
    name: "en-passant-mate",
    start: "fen brkbn1rn/pppppp1p/7q/8/3PP1p1/6N1/PPP2PPP/BRKBNQR1 w GBgb - 2 4",
    steps: &["play f2f4", "play g4f3 > checkmate black"],
  },
  // The record: what is refused, what is taken back, what can be looked at.
  Script {
    name: "refusals",
    start: "start 518",
    steps: &[
      "undo = nothing",
      "redo = nothing",
      "play e2e5 = illegal",
      "play e2e9 = malformed",
      "play e2 = malformed",
      "play e2e4",
      "inspect 0",
      "inspect 1",
      "inspect 2 = nothing",
    ],
  },
  Script {
    name: "a-move-after-an-undo-drops-what-was-undone",
    start: "start 518",
    steps: &[
      "play e2e4 e7e5 g1f3",
      "undo",
      "undo",
      "inspect 2 = nothing",
      "play e7e6",
      "redo = nothing",
      "inspect 1",
    ],
  },
  // Starts: one given as ordinary chess spells its rights, and the first and the last.
  Script {
    name: "both-sides-castle-with-the-rook-alone",
    start: "fen rnqbbnkr/pppppppp/8/8/8/8/PPPPPPPP/RNQBBNKR w KQkq - 0 1",
    steps: &["play f1g3 f8g6 g1h1 g8h8"],
  },
  Script {
    name: "the-first-start",
    start: "start 0",
    steps: &["play e2e4"],
  },
  Script {
    name: "the-last-start",
    start: "start 959",
    steps: &["play e2e4"],
  },
];

/// The game a `start` or a `fen` line begins.
fn begin(command: &str, argument: &str) -> Game {
  let start = match command {
    "start" => {
      let number: u16 = argument.parse().expect(argument);
      Position::start(ScharnaglId::try_from(number).expect(argument))
    }
    "fen" => argument.parse().expect(argument),
    other => panic!("a game begins with start or fen, not {other}"),
  };
  Game::new(start)
}

/// Does what a line says to a game and gives the line back as the game then has it.
fn run(game: &mut Game, command: &str, argument: &str) -> String {
  let mut seen = None;
  let outcome = match command {
    "play" => match argument.parse::<Move>().map(|mv| game.play(mv).map(|_| ())) {
      Err(_) => "malformed",
      Ok(Ok(())) => "played",
      Ok(Err(PlayError::Illegal(_))) => "illegal",
      Ok(Err(PlayError::GameOver)) => "game-over",
    },
    "undo" if game.undo() => "done",
    "redo" if game.redo() => "done",
    "undo" | "redo" => "nothing",
    "inspect" => {
      seen = argument
        .parse()
        .ok()
        .filter(|ply| game.inspect(*ply).is_some());
      if seen.is_some() { "seen" } else { "nothing" }
    }
    other => panic!("{other} is not a command"),
  };
  let view = seen
    .and_then(|ply| game.inspect(ply))
    .unwrap_or_else(|| game.live());
  render(command, argument, outcome, game, &view)
}

/// What has come of a game, as field 6 has it.
fn status(status: Status) -> &'static str {
  match status {
    Status::Ongoing => "ongoing",
    Status::Checkmate {
      winner: Color::White,
    } => "checkmate white",
    Status::Checkmate {
      winner: Color::Black,
    } => "checkmate black",
    Status::Draw(DrawReason::Stalemate) => "draw stalemate",
    Status::Draw(DrawReason::InsufficientMaterial) => "draw insufficient-material",
    Status::Draw(DrawReason::FivefoldRepetition) => "draw fivefold-repetition",
    Status::Draw(DrawReason::SeventyFiveMoves) => "draw seventy-five-moves",
  }
}

/// One line: a command, what it came to, the game, and the position to show.
fn render(command: &str, argument: &str, outcome: &str, game: &Game, view: &View<'_>) -> String {
  let status = status(game.status());
  let moves: Vec<String> = {
    let mut moves: Vec<String> = view
      .position
      .described_moves()
      .iter()
      .map(|legal| format!("{}:{}", legal.mv, legal.san))
      .collect();
    moves.sort();
    moves
  };
  [
    command.to_owned(),
    argument.to_owned(),
    outcome.to_owned(),
    game.revision().to_string(),
    game.start_id().map_or("-".to_owned(), |id| id.to_string()),
    status.to_owned(),
    game.can_undo().to_string(),
    game.can_redo().to_string(),
    view.ply.to_string(),
    view.position.to_string(),
    view.position.is_check().to_string(),
    view.repetitions.to_string(),
    view.last_move.map_or("-".to_owned(), last_move),
    if moves.is_empty() {
      "-".to_owned()
    } else {
      moves.join(" ")
    },
  ]
  .join("\t")
}

/// A move as field 13 has it.
fn last_move(played: &Described) -> String {
  let kind = match played.kind {
    MoveKind::Normal => "normal".to_owned(),
    MoveKind::EnPassant { pawn } => format!("en-passant {pawn}"),
    MoveKind::Castle {
      wing,
      king_to,
      rook_from,
      rook_to,
    } => format!(
      "castle {} {king_to} {rook_from} {rook_to}",
      match wing {
        Wing::King => "king",
        Wing::Queen => "queen",
      }
    ),
  };
  format!(
    "{} {} {} {} {kind}",
    played.mv,
    played.san,
    played.role.char(),
    played.captured.map_or('-', Role::char)
  )
}

/// A script played out: the game as the script leaves it, and a line for its start and for
/// every command after.
struct Played {
  name: &'static str,
  game: Game,
  lines: Vec<String>,
}

/// Plays a script out. Every step has to come to what the script says of it.
fn play(script: &Script) -> Played {
  let name = script.name;
  let (command, argument) = script.start.split_once(' ').expect(script.start);
  let mut game = begin(command, argument);
  let mut lines = vec![render(command, argument, "ok", &game, &game.live())];
  for step in script.steps {
    let (step, status) = match step.split_once(" > ") {
      Some((step, status)) => (step, Some(status)),
      None => (*step, None),
    };
    let (step, refused) = match step.split_once(" = ") {
      Some((step, refused)) => (step, Some(refused)),
      None => (step, None),
    };
    let mut words = step.split_whitespace();
    let command = words.next().expect(step);
    let success = match command {
      "play" => "played",
      "undo" | "redo" => "done",
      "inspect" => "seen",
      other => panic!("{name}: {other} is not a command"),
    };
    let mut arguments: Vec<&str> = words.collect();
    if arguments.is_empty() {
      arguments.push("-");
    }
    let last = arguments.len() - 1;
    for (index, argument) in arguments.into_iter().enumerate() {
      let line = run(&mut game, command, argument);
      let fields: Vec<&str> = line.split('\t').collect();
      let (outcome, status) = if index == last {
        (refused.unwrap_or(success), status)
      } else {
        (success, None)
      };
      assert_eq!(fields[2], outcome, "{name}: {command} {argument}");
      if let Some(status) = status {
        assert_eq!(fields[5], status, "{name}: after {command} {argument}");
      }
      lines.push(line);
    }
  }
  Played { name, game, lines }
}

/// What `games.tsv` holds: every script played out, a line for each command.
fn games() -> String {
  let mut text = GAMES_HEADER.to_owned();
  for script in SCRIPTS {
    let played = play(script);
    text.push_str(&format!("\ngame\t{}\n", played.name));
    for line in played.lines {
      text.push_str(&line);
      text.push('\n');
    }
  }
  text
}

/// What `games.pgn` holds: every script's game as it is left, written out, each named for its
/// script and an empty line between them.
fn pgn() -> String {
  SCRIPTS
    .iter()
    .map(|script| {
      let played = play(script);
      played.game.pgn(&[("Event", played.name)])
    })
    .collect::<Vec<String>>()
    .join("\n")
}

/// What `starts.tsv` holds: a line for each of the 960 starts.
fn starts() -> String {
  let mut text = STARTS_HEADER.to_owned();
  text.push('\n');
  for number in 0..ScharnaglId::COUNT {
    let id = ScharnaglId::try_from(number).expect("a number from 0 to 959");
    let start = Position::start(id);
    text.push_str(&format!(
      "{id}\t{start}\t{}\t{}\n",
      perft(&start, 1),
      perft(&start, 2)
    ));
  }
  text
}

/// Something that may be missing: itself, or `-`.
fn or_dash<T: ToString>(value: Option<T>) -> String {
  value.map_or("-".to_owned(), |value| value.to_string())
}

/// Several things with a space between them, or `-` for none.
fn spaced(words: Vec<String>) -> String {
  if words.is_empty() {
    "-".to_owned()
  } else {
    words.join(" ")
  }
}

fn side(color: Color) -> &'static str {
  match color {
    Color::White => "white",
    Color::Black => "black",
  }
}

fn evaluation(evaluation: Evaluation) -> String {
  match evaluation {
    Evaluation::Centipawns(centipawns) => format!("cp {centipawns}"),
    Evaluation::Mate { winner, moves } => format!("mate {} {moves}", side(winner)),
  }
}

/// What a line says, or what was found, in thirteen fields.
fn analysis(analysis: &Analysis) -> String {
  let bound = match analysis.bound {
    ScoreBound::Exact => "exact",
    ScoreBound::Lower => "lower",
    ScoreBound::Upper => "upper",
  };
  let odds = analysis
    .odds
    .map(|odds| format!("{} {} {}", odds.white, odds.draw, odds.black));
  let line = analysis
    .line
    .iter()
    .map(|told| format!("{}:{}", told.mv, told.san))
    .collect();
  let written = analysis.line_uci.iter().map(Move::to_string).collect();
  [
    or_dash(analysis.depth),
    or_dash(analysis.selective_depth),
    or_dash(analysis.evaluation.map(evaluation)),
    bound.to_owned(),
    or_dash(odds),
    or_dash(analysis.nodes),
    or_dash(analysis.nodes_per_second),
    or_dash(analysis.hash_full),
    or_dash(analysis.tablebase_hits),
    or_dash(analysis.elapsed_ms),
    or_dash(analysis.best.as_ref().map(last_move)),
    spaced(line),
    spaced(written),
  ]
  .join("\t")
}

/// One thing an engine can be set to: its name, its kind, and what the kind has.
fn offer(offered: &OfferedOption) -> String {
  let kind = match &offered.kind {
    OfferedKind::Check { default } => format!("check {}", or_dash(*default)),
    OfferedKind::Spin { default, min, max } => format!(
      "spin {} {} {}",
      or_dash(*default),
      or_dash(*min),
      or_dash(*max)
    ),
    OfferedKind::Combo { default, choices } => {
      format!("combo {} {}", or_dash(default.as_ref()), choices.join("/"))
    }
    OfferedKind::Button => "button".to_owned(),
    OfferedKind::Text { default } => format!(
      "text {}",
      match default.as_deref() {
        None => "-",
        Some("") => "<empty>",
        Some(text) => text,
      }
    ),
  };
  format!("{} {kind}", offered.name)
}

/// Why a request has no answer, in words a file can hold.
fn failure(failure: &Failure) -> String {
  match failure {
    Failure::Gone(reason) => format!("gone {reason}"),
    Failure::NoMove => "no-move".to_owned(),
    Failure::NotAMove(_) => "not-a-move".to_owned(),
    Failure::Illegal(mv) => format!("illegal {mv}"),
    Failure::Unsupported(OptionError::NotOffered { option }) => format!("not-offered {option}"),
    Failure::Unsupported(OptionError::OutOfRange {
      option,
      value,
      min,
      max,
    }) => format!(
      "out-of-range {option} {value} {} {}",
      or_dash(*min),
      or_dash(*max)
    ),
  }
}

/// One thing a session answered with, as a line of `sessions.tsv` after its `=`.
fn output(output: &SessionOutput) -> String {
  let about = |request: &RequestId, asked: &Asked| {
    format!(
      "{request}\t{}\t{}\t{}\t{}",
      asked.game_id, asked.revision, asked.ply, asked.position
    )
  };
  match output {
    SessionOutput::Send(line) => format!("send\t{line}"),
    SessionOutput::Named {
      name,
      author,
      options,
    } => format!(
      "named\t{}\t{}\t{}",
      or_dash(name.as_ref()),
      or_dash(author.as_ref()),
      // An engine that says nothing of what it can be set to: missing, as all else is.
      if options.is_empty() {
        "-".to_owned()
      } else {
        options
          .iter()
          .map(offer)
          .collect::<Vec<String>>()
          .join(" | ")
      }
    ),
    SessionOutput::Progress {
      request,
      asked,
      rank,
      analysis: said,
    } => format!(
      "progress\t{}\t{rank}\t{}",
      about(request, asked),
      analysis(said)
    ),
    SessionOutput::Answered {
      request,
      asked,
      answer,
    } => {
      let answer = match answer {
        Answer::Found {
          engine,
          analysis: found,
        } => format!("found\t{}\t{}", or_dash(engine.as_ref()), analysis(found)),
        Answer::Over {
          status: over,
          evaluation: stands,
        } => format!("over\t{}\t{}", status(*over), evaluation(*stands)),
        Answer::Cancelled => "cancelled".to_owned(),
        Answer::Failed(why) => format!("failed\t{}\t{why}", failure(why)),
      };
      format!("answered\t{}\t{answer}", about(request, asked))
    }
  }
}

/// Does what one line of `sessions.tsv` says to a session, and gives what came of it: the
/// lines that follow it in the file, without their `=`. `asked` holds the number each ask of
/// the conversation was given, in order.
fn come_of(
  session: &mut Session,
  asked: &mut Vec<RequestId>,
  command: &str,
  rest: &str,
) -> Vec<String> {
  let mut lines = Vec::new();
  let outputs = match command {
    "hear" => session.read(rest),
    "do" => {
      let (verb, fields) = fields(rest);
      match verb {
        "start" => session.start(),
        "ask" => {
          let ask = ScriptedAsk::read(&fields);
          let (request, outputs) = session.ask(ask.request()).expect("a position the game has");
          asked.push(request);
          lines.push(format!("asked\t{request}"));
          outputs
        }
        "cancel" => {
          let number: usize = fields["ask"].parse().expect("which ask");
          session.cancel(asked[number - 1])
        }
        "gone" => session.gone(fields["reason"]),
        other => panic!("a caller does not {other}"),
      }
    }
    other => panic!("{other} begins no line of a session"),
  };
  lines.extend(outputs.iter().map(output));
  lines
}

/// What `sessions.tsv` holds: every recorded conversation that says what the caller did, put
/// to a session, with what came of each line.
fn sessions() -> String {
  let mut text = SESSIONS_HEADER.to_owned();
  for (name, lines) in conversations() {
    if !lines.iter().any(|line| matches!(line, Line::Did(_))) {
      continue;
    }
    text.push_str(&format!("\nsession\t{name}\n"));
    let mut session = Session::new();
    let mut asked = Vec::new();
    for line in &lines {
      let (command, rest) = match line {
        // What was sent is among what comes of the lines before it.
        Line::Sent(_) => continue,
        // An empty line says nothing, and a line that ends in a tab is easily lost.
        Line::Wrote(said) if said.is_empty() => continue,
        Line::Wrote(said) => ("hear", said),
        Line::Did(did) => ("do", did),
      };
      text.push_str(&format!("{command}\t{rest}\n"));
      for came in come_of(&mut session, &mut asked, command, rest) {
        text.push_str(&format!("=\t{came}\n"));
      }
    }
  }
  text
}

/// Holds a committed file to what it should be, or writes it when that is asked for. The two
/// are held together line by line, so a checkout that ends its lines another way still passes.
fn check(name: &str, text: &str) {
  let path = format!("{FOLDER}/{name}");
  if std::env::var_os(WRITE).is_some() {
    fs::write(&path, text).unwrap_or_else(|refused| panic!("{path}: {refused}"));
    return;
  }
  let again = format!("to write it again: {WRITE}=1 cargo test -p chessdown fixtures");
  let committed =
    fs::read_to_string(&path).unwrap_or_else(|refused| panic!("{path}: {refused}\n{again}"));
  let (theirs, ours): (Vec<&str>, Vec<&str>) =
    (committed.lines().collect(), text.lines().collect());
  // A whole file is too much to print. The first line that differs says what changed.
  let differs = theirs
    .iter()
    .zip(&ours)
    .position(|(theirs, ours)| theirs != ours)
    .or((theirs.len() != ours.len()).then_some(theirs.len().min(ours.len())));
  if let Some(index) = differs {
    panic!(
      "{name} line {}:\n committed: {}\n now:       {}\n{again}",
      index + 1,
      theirs.get(index).unwrap_or(&"(the file ends)"),
      ours.get(index).unwrap_or(&"(nothing more)")
    );
  }
}

#[test]
fn the_committed_games_are_what_the_scripts_give() {
  check("games.tsv", &games());
}

#[test]
fn the_games_replay_from_nothing_but_their_own_lines() {
  // What another runtime does: read each line's command, do it, and hold the game to the line.
  let text = games();
  let mut game: Option<Game> = None;
  let mut commands = 0;
  for (index, line) in text.lines().enumerate() {
    if line.is_empty() || line.starts_with('#') {
      continue;
    }
    let mut fields = line.split('\t');
    let (Some(command), Some(argument)) = (fields.next(), fields.next()) else {
      panic!(
        "line {}: a command and its argument are expected",
        index + 1
      );
    };
    let ours = match command {
      "game" => {
        game = None;
        continue;
      }
      "start" | "fen" => {
        let begun = game.insert(begin(command, argument));
        render(command, argument, "ok", begun, &begun.live())
      }
      _ => run(
        game.as_mut().expect("a game that has begun"),
        command,
        argument,
      ),
    };
    assert_eq!(ours, line, "line {}", index + 1);
    assert_eq!(line.split('\t').count(), 14, "line {}", index + 1);
    commands += 1;
  }
  let scripted: usize = SCRIPTS.iter().map(|script| play(script).lines.len()).sum();
  assert_eq!(commands, scripted);
}

#[test]
fn the_committed_pgn_is_the_scripted_games_written_out() {
  check("games.pgn", &pgn());
}

#[test]
fn the_written_games_read_back_as_the_scripts_left_them() {
  let text = pgn();
  let read: Vec<_> = PgnReader::new(&text).collect();
  assert_eq!(read.len(), SCRIPTS.len());
  for (read, script) in read.into_iter().zip(SCRIPTS) {
    let played = play(script);
    let read = read.unwrap_or_else(|refused| panic!("{}: {refused}", played.name));
    assert_eq!(read.tag("Event"), Some(played.name));
    assert_eq!(read.game.start(), played.game.start(), "{}", played.name);
    assert_eq!(read.game.moves(), played.game.moves(), "{}", played.name);
    assert_eq!(read.game.status(), played.game.status(), "{}", played.name);
  }
}

#[test]
fn the_committed_starts_are_the_960() {
  let text = starts();
  let lines: Vec<&str> = text
    .lines()
    .filter(|line| !line.is_empty() && !line.starts_with('#'))
    .collect();
  assert_eq!(lines.len(), 960);
  // The start of ordinary chess, with the counts everyone knows for it.
  assert_eq!(
    lines[518],
    "518\trnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1\t20\t400"
  );
  check("starts.tsv", &text);
}

#[test]
fn the_committed_sessions_are_what_the_recordings_give() {
  check("sessions.tsv", &sessions());
}

#[test]
fn the_sessions_are_written_as_their_file_says_they_are() {
  // Lines written here by hand, from the recordings and the words at the top of the file.
  let text = sessions();
  let after_two_moves = "rnqbb1kr/pppppppp/6n1/8/8/6N1/PPPPPPPP/RNQBB1KR w HAha - 2 2";
  let busy = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w HAha - 0 1";
  for line in [
    "session\ta-session".to_owned(),
    "do\tstart".to_owned(),
    "=\tsend\tuci".to_owned(),
    "hear\tid name Stockfish 19 WASM".to_owned(),
    "=\tnamed\tStockfish 19 WASM\tthe Stockfish developers (see AUTHORS file)\tThreads spin 1 \
     1 1 | Hash spin 16 1 33554432 | Clear Hash button | Ponder check false | MultiPV spin 1 1 \
     256 | Skill Level spin 20 0 20 | Move Overhead spin 10 0 5000 | nodestime spin 0 0 10000 | \
     UCI_Chess960 check false | UCI_LimitStrength check false | UCI_Elo spin 1320 1320 3190 | \
     UCI_ShowWDL check false | EvalFile text nn-1a298aa575a0.nnue"
      .to_owned(),
    "=\tasked\t1".to_owned(),
    "=\tsend\tsetoption name UCI_ShowWDL value true".to_owned(),
    // The first line Stockfish wrote of the first search: `info depth 1 seldepth 2 multipv 1
    // score cp 79 wdl 300 699 1 nodes 22 nps 11000 hashfull 0 time 2 pv h2h4`.
    format!(
      "=\tprogress\t1\tone\t2\t2\t{after_two_moves}\t1\t1\t2\tcp 79\texact\t300 699 \
       1\t22\t11000\t0\t-\t2\t-\th2h4:h4\th2h4"
    ),
    // And what it found: `info depth 6 seldepth 7 multipv 1 score cp 61 wdl 173 825 2 nodes
    // 1562 nps 260333 hashfull 0 time 6 pv d2d4 e7e6`, and `bestmove d2d4`.
    format!(
      "=\tanswered\t1\tone\t2\t2\t{after_two_moves}\tfound\tStockfish 19 \
       WASM\t6\t7\tcp 61\texact\t173 825 2\t1562\t260333\t0\t-\t6\td2d4 d4 p - \
       normal\td2d4:d4 e7e6:e6\td2d4 e7e6"
    ),
    "=\tanswered\t5\tthree\t0\t0\tR5k1/5ppp/8/8/8/8/8/4K3 b - - 1 1\tover\tcheckmate \
     white\tmate white 0"
      .to_owned(),
    format!("=\tanswered\t1\tone\t0\t0\t{busy}\tcancelled"),
    format!(
      "=\tanswered\t1\tone\t0\t0\t{busy}\tfailed\tgone the engine ended\tthe engine is \
       gone: the engine ended"
    ),
    format!(
      "=\tanswered\t1\tone\t2\t2\t{after_two_moves}\tfailed\tout-of-range Threads 64 1 \
       1\tthe engine takes 1 to 1 for Threads, and not 64"
    ),
    format!(
      "=\tanswered\t2\tone\t2\t2\t{after_two_moves}\tfailed\tnot-offered \
       SyzygyPath\tthe engine has no option SyzygyPath to set"
    ),
  ] {
    assert!(
      text.lines().any(|written| written == line),
      "no line is {line:?}"
    );
  }
  // No line ends in a tab or a space, which a checkout or an editor might take away.
  assert!(text.lines().all(|line| line == line.trim_end()));
}

#[test]
fn the_sessions_replay_from_nothing_but_their_own_lines() {
  // What another runtime does: read each line, do what it says to a session, and hold what
  // comes of it to the lines that follow.
  let text = sessions();
  let mut lines = text
    .lines()
    .filter(|line| !line.is_empty() && !line.starts_with('#'))
    .peekable();
  let mut session = Session::new();
  let mut asked = Vec::new();
  let (mut conversations, mut heard, mut came) = (0, 0, 0);
  while let Some(line) = lines.next() {
    let (command, rest) = line.split_once('\t').expect(line);
    if command == "session" {
      session = Session::new();
      asked.clear();
      conversations += 1;
      continue;
    }
    let ours = come_of(&mut session, &mut asked, command, rest);
    let mut theirs = Vec::new();
    while let Some(next) = lines.next_if(|next| next.starts_with("=\t")) {
      theirs.push(next.strip_prefix("=\t").expect(next).to_owned());
    }
    assert_eq!(ours, theirs, "after {line}");
    heard += 1;
    came += ours.len();
  }
  assert_eq!(conversations, 5);
  assert!(heard > 250 && came > 250, "{heard} lines, {came} outcomes");
}
