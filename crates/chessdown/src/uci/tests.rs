use std::fs;

use proptest::prelude::*;

use super::*;
use crate::error::{LimitError, OptionError, ParseMoveError};
use crate::game::Game;
use crate::position::Position;
use crate::start::ScharnaglId;
use crate::testing::{recorded, sent};

/// Conversations recorded from Stockfish 19. The file's own first lines say how.
const RECORDED: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/../chessdown-node/__test__/fixtures/stockfish.txt"
);

fn mv(text: &str) -> Move {
  text.parse().expect(text)
}

fn moves<const N: usize>(texts: [&str; N]) -> Vec<Move> {
  texts.into_iter().map(mv).collect()
}

/// The line as an `info` line, which it has to be.
fn info(line: &str) -> Info {
  match EngineLine::read(line) {
    EngineLine::Info(info) => info,
    other => panic!("{line:?} was read as {other:?}"),
  }
}

/// The line as one that says what an engine can be set to, which it has to be.
fn offered(line: &str) -> OfferedOption {
  match EngineLine::read(line) {
    EngineLine::Offered(offered) => offered,
    other => panic!("{line:?} was read as {other:?}"),
  }
}

/// Every line the engine wrote in the recorded conversations, in order.
fn written_by_the_engine() -> Vec<String> {
  fs::read_to_string(RECORDED)
    .expect(RECORDED)
    .lines()
    .filter_map(|line| line.strip_prefix('<'))
    .map(|line| line.trim().to_owned())
    .collect()
}

#[test]
fn an_engine_names_itself_and_says_when_it_is_ready() {
  assert_eq!(
    EngineLine::read("id name Stockfish 19 WASM"),
    EngineLine::Name("Stockfish 19 WASM".to_owned())
  );
  assert_eq!(
    EngineLine::read("id author the Stockfish developers (see AUTHORS file)"),
    EngineLine::Author("the Stockfish developers (see AUTHORS file)".to_owned())
  );
  assert_eq!(EngineLine::read("uciok"), EngineLine::UciOk);
  assert_eq!(EngineLine::read("readyok"), EngineLine::ReadyOk);
}

#[test]
fn an_info_line_gives_every_field_it_has() {
  // As Stockfish 19 wrote it, 200 ms into a search.
  assert_eq!(
    info(
      "info depth 16 seldepth 31 multipv 1 score cp 20 upperbound wdl 39 953 8 nodes 158538 \
       nps 792690 hashfull 54 time 200 pv h2h4 h7h5"
    ),
    Info {
      depth: Some(16),
      selective_depth: Some(31),
      multipv: Some(1),
      score: Some(Score::Centipawns(20)),
      bound: ScoreBound::Upper,
      wdl: Some(Wdl {
        win: 39,
        draw: 953,
        loss: 8,
      }),
      nodes: Some(158_538),
      nodes_per_second: Some(792_690),
      hash_full: Some(54),
      tablebase_hits: None,
      elapsed_ms: Some(200),
      pv: moves(["h2h4", "h7h5"]),
    }
  );
  // Stockfish writes no tablebase hits when it has no tablebases. The protocol's word for
  // them is `tbhits`.
  assert_eq!(
    info("info depth 5 tbhits 3 nodes 10").tablebase_hits,
    Some(3)
  );
  // What a line does not say, it does not have.
  assert_eq!(
    info("info depth 0 score mate 0"),
    Info {
      depth: Some(0),
      score: Some(Score::Mate(0)),
      ..Info::default()
    }
  );
}

#[test]
fn a_score_is_centipawns_or_a_mate_as_the_side_to_move_has_it() {
  for (line, score) in [
    // The side to move mates in one, is mated in one, and is mated already.
    (
      "info depth 6 seldepth 2 multipv 1 score mate 1 wdl 1000 0 0 nodes 90 nps 90000 hashfull 0 \
       time 1 pv a1a8",
      Score::Mate(1),
    ),
    (
      "info depth 6 seldepth 3 multipv 1 score mate -1 wdl 0 0 1000 nodes 13 nps 13000 hashfull \
       0 time 1 pv f2f4 g4f3",
      Score::Mate(-1),
    ),
    ("info depth 0 score mate 0", Score::Mate(0)),
    // A stalemate, and a side that is losing.
    ("info depth 0 score cp 0", Score::Centipawns(0)),
    (
      "info depth 13 seldepth 23 multipv 1 score cp -227 upperbound wdl 0 6 994 nodes 69870 nps \
       767802 hashfull 27 time 91 pv d5e6 a6e2",
      Score::Centipawns(-227),
    ),
  ] {
    assert_eq!(info(line).score, Some(score), "{line}");
  }
}

#[test]
fn a_score_may_be_only_a_bound_on_the_score() {
  let lower = "info depth 11 seldepth 18 multipv 1 score cp 24 lowerbound wdl 47 946 7 nodes \
               20009 nps 909500 hashfull 8 time 22 pv h2h4 h7h5";
  let upper = "info depth 24 seldepth 42 multipv 1 score cp -263 upperbound wdl 0 2 998 nodes \
               2594125 nps 741178 hashfull 793 time 3500 pv e2a6 h3g2";
  let exact = "info depth 6 seldepth 7 multipv 1 score cp 34 wdl 67 928 5 nodes 6366 nps 1273200 \
               hashfull 1 time 5 pv h2h4 h7h5 e2e4";
  assert_eq!(info(lower).bound, ScoreBound::Lower);
  assert_eq!(info(upper).bound, ScoreBound::Upper);
  assert_eq!(info(exact).bound, ScoreBound::Exact);
  // A bound is still a score, and the rest of the line is still read.
  assert_eq!(info(lower).score, Some(Score::Centipawns(24)));
  assert_eq!(
    info(lower).wdl,
    Some(Wdl {
      win: 47,
      draw: 946,
      loss: 7
    })
  );
}

#[test]
fn the_line_of_play_is_read_as_moves() {
  // A castle is the king's square and then its rook's, and a pawn says what it becomes.
  assert_eq!(
    info(
      "info depth 6 seldepth 8 multipv 2 score cp 30 wdl 58 936 6 nodes 6366 nps 1273200 \
       hashfull 1 time 5 pv d2d4 e7e6 e2e4 d7d6 g1h1"
    )
    .pv,
    moves(["d2d4", "e7e6", "e2e4", "d7d6", "g1h1"])
  );
  let promotion = info(
    "info depth 7 seldepth 9 multipv 1 score cp 472 wdl 1000 0 0 nodes 1227 nps 1227000 hashfull \
     0 time 1 pv a7b8r e8f7 b8b2",
  );
  assert_eq!(promotion.pv, moves(["a7b8r", "e8f7", "b8b2"]));
  // The line is read as far as it is moves, and what is read stands.
  assert_eq!(
    info("info depth 3 pv e2e4 e7e5 castles g1f3").pv,
    moves(["e2e4", "e7e5"])
  );
  assert_eq!(info("info depth 3 pv").pv, Vec::new());
  // Which line of several it is, when the engine is asked for more than one.
  assert_eq!(
    info(
      "info depth 6 seldepth 12 multipv 3 score cp 28 wdl 54 940 6 nodes 6366 nps 1273200 \
       hashfull 1 time 5 pv c2c4 e7e6"
    )
    .multipv,
    Some(3)
  );
}

#[test]
fn a_best_move_ends_a_search() {
  assert_eq!(
    EngineLine::read("bestmove f2f4 ponder g4f3"),
    EngineLine::BestMove {
      best: Ok(Some(mv("f2f4"))),
      ponder: Some(mv("g4f3")),
    }
  );
  assert_eq!(
    EngineLine::read("bestmove a1a8"),
    EngineLine::BestMove {
      best: Ok(Some(mv("a1a8"))),
      ponder: None,
    }
  );
  assert_eq!(
    EngineLine::read("bestmove a7b8r ponder e8f7"),
    EngineLine::BestMove {
      best: Ok(Some(mv("a7b8r"))),
      ponder: Some(mv("e8f7")),
    }
  );
}

#[test]
fn a_side_with_no_move_has_no_best_move() {
  // Stockfish's answer for a side that is mated or stalemated, and the protocol's own way of
  // writing no move. Neither is ever taken for a move.
  for line in ["bestmove (none)", "bestmove 0000"] {
    assert_eq!(
      EngineLine::read(line),
      EngineLine::BestMove {
        best: Ok(None),
        ponder: None,
      },
      "{line}"
    );
  }
}

#[test]
fn a_best_move_that_is_no_move_still_ends_the_search_and_says_so() {
  assert_eq!(
    EngineLine::read("bestmove e2e9 ponder e7e5"),
    EngineLine::BestMove {
      best: Err(ParseMoveError("e2e9".to_owned())),
      ponder: Some(mv("e7e5")),
    }
  );
  assert_eq!(
    EngineLine::read("bestmove"),
    EngineLine::BestMove {
      best: Err(ParseMoveError(String::new())),
      ponder: None,
    }
  );
  // A move to think on that is no move is no reason to doubt the best one.
  assert_eq!(
    EngineLine::read("bestmove e2e4 ponder zz"),
    EngineLine::BestMove {
      best: Ok(Some(mv("e2e4"))),
      ponder: None,
    }
  );
}

#[test]
fn what_the_reader_has_no_use_for_is_passed_over() {
  for line in [
    "",
    "   ",
    "Stockfish 19 WASM by the Stockfish developers (see AUTHORS file)",
    "info string Network replica 1: Local memory. Shared memory not supported by the OS.",
    // Words of the protocol this reader keeps nothing of.
    "info refutation d1h5 g6h5",
    "info currline 1 e2e4 e7e5",
    "id",
    "id version 19",
    "info",
    "registration ok",
    "not a line of the protocol at all",
  ] {
    assert_eq!(EngineLine::read(line), EngineLine::Other, "{line:?}");
  }
}

#[test]
fn a_word_the_reader_does_not_know_does_not_cost_the_words_it_does() {
  // The move being searched, which the protocol has and Stockfish 19 did not write here.
  assert_eq!(
    info("info depth 3 currmove e2e4 currmovenumber 1 nodes 55"),
    Info {
      depth: Some(3),
      nodes: Some(55),
      ..Info::default()
    }
  );
  // A word that should be followed by a number and is not: the word is dropped, and what
  // follows is read as what it is.
  assert_eq!(
    info("info depth seldepth 5 nodes many time 9"),
    Info {
      selective_depth: Some(5),
      elapsed_ms: Some(9),
      ..Info::default()
    }
  );
  // A number too large for what it counts, a score of no kind, and odds that are not three.
  assert_eq!(
    info("info depth 99999999999999999999 score huge wdl 10 20 nodes 7"),
    Info {
      nodes: Some(7),
      ..Info::default()
    }
  );
  // Text after `string` is the engine talking, whatever words are in it.
  assert_eq!(
    info("info depth 2 string depth 9 nodes 4"),
    Info {
      depth: Some(2),
      ..Info::default()
    }
  );
  // However the line is spaced, and however it ends.
  assert_eq!(
    info("  info\tdepth  4   score cp -12  pv  e2e4 \r"),
    Info {
      depth: Some(4),
      score: Some(Score::Centipawns(-12)),
      pv: moves(["e2e4"]),
      ..Info::default()
    }
  );
}

#[test]
fn an_engine_says_what_it_can_be_set_to() {
  let spin = |default, min, max| OfferedKind::Spin {
    default: Some(default),
    min: Some(min),
    max: Some(max),
  };
  let check = |default| OfferedKind::Check {
    default: Some(default),
  };
  let text = |default: &str| OfferedKind::Text {
    default: Some(default.to_owned()),
  };
  let combo = |default: &str, choices: &[&str]| OfferedKind::Combo {
    default: Some(default.to_owned()),
    choices: choices.iter().map(|choice| (*choice).to_owned()).collect(),
  };
  for (line, name, kind) in [
    // As Stockfish 19 wrote them.
    (
      "option name Threads type spin default 1 min 1 max 1",
      "Threads",
      spin(1, 1, 1),
    ),
    (
      "option name Hash type spin default 16 min 1 max 33554432",
      "Hash",
      spin(16, 1, 33_554_432),
    ),
    (
      "option name Clear Hash type button",
      "Clear Hash",
      OfferedKind::Button,
    ),
    (
      "option name Ponder type check default false",
      "Ponder",
      check(false),
    ),
    (
      "option name Skill Level type spin default 20 min 0 max 20",
      "Skill Level",
      spin(20, 0, 20),
    ),
    (
      "option name UCI_Chess960 type check default false",
      "UCI_Chess960",
      check(false),
    ),
    (
      "option name UCI_Elo type spin default 1320 min 1320 max 3190",
      "UCI_Elo",
      spin(1320, 1320, 3190),
    ),
    (
      "option name EvalFile type string default nn-1a298aa575a0.nnue",
      "EvalFile",
      text("nn-1a298aa575a0.nnue"),
    ),
    // By the protocol's wording, for what this build has no line of: text that is empty,
    // text of two words, a number below zero, a switch that starts on, and a choice.
    (
      "option name SyzygyPath type string default <empty>",
      "SyzygyPath",
      text(""),
    ),
    (
      "option name Book File type string default my book.bin",
      "Book File",
      text("my book.bin"),
    ),
    (
      "option name Contempt type spin default 24 min -100 max 100",
      "Contempt",
      spin(24, -100, 100),
    ),
    (
      "option name UCI_AnalyseMode type check default true",
      "UCI_AnalyseMode",
      check(true),
    ),
    (
      "option name Style type combo default Normal var Solid var Normal var Risky",
      "Style",
      combo("Normal", &["Solid", "Normal", "Risky"]),
    ),
    (
      "option name Analysis Contempt type combo default Both var Off var White Side var Both",
      "Analysis Contempt",
      combo("Both", &["Off", "White Side", "Both"]),
    ),
  ] {
    assert_eq!(
      offered(line),
      OfferedOption {
        name: name.to_owned(),
        kind
      },
      "{line}"
    );
  }
}

#[test]
fn what_an_engine_can_be_set_to_is_read_as_far_as_it_makes_sense() {
  let spin = |default, min, max| OfferedKind::Spin { default, min, max };
  for (line, kind) in [
    // A number that is no number is left out, and so is one that is not there.
    (
      "option name Threads type spin default many min 1 max 8",
      spin(None, Some(1), Some(8)),
    ),
    ("option name Threads type spin", spin(None, None, None)),
    (
      "option name Threads type spin max 8",
      spin(None, None, Some(8)),
    ),
    (
      "option name Ponder type check",
      OfferedKind::Check { default: None },
    ),
    (
      "option name Ponder type check default perhaps",
      OfferedKind::Check { default: None },
    ),
    (
      "option name Log type string",
      OfferedKind::Text { default: None },
    ),
    // Some engines write an empty text as nothing at all.
    (
      "option name Log type string default",
      OfferedKind::Text {
        default: Some(String::new()),
      },
    ),
    (
      "option name Style type combo",
      OfferedKind::Combo {
        default: None,
        choices: Vec::new(),
      },
    ),
  ] {
    assert_eq!(offered(line).kind, kind, "{line}");
  }
  // With no name, no kind, or a kind nobody knows, it is no option.
  for line in [
    "option",
    "option name",
    "option name Threads",
    "option name Threads type",
    "option name Threads type dial default 1 min 1 max 8",
    "option name type spin default 1",
    "option type spin default 1",
    "option Threads type spin default 1",
    "option title Threads type spin default 1",
  ] {
    assert_eq!(EngineLine::read(line), EngineLine::Other, "{line}");
  }
}

/// The word after the first `key` in a line, as far as the line of play, which is how these
/// tests find a field on their own.
fn after<'a>(words: &[&'a str], key: &str) -> Option<&'a str> {
  let end = words
    .iter()
    .position(|word| *word == "pv")
    .unwrap_or(words.len());
  let at = words[..end].iter().position(|word| *word == key)?;
  words.get(at + 1).copied()
}

#[test]
fn every_line_stockfish_wrote_is_read_as_what_it_says() {
  let lines = written_by_the_engine();
  let (mut infos, mut bests, mut bounds, mut mates, mut none, mut third) = (0, 0, 0, 0, 0, 0);
  let mut options = 0;
  for line in &lines {
    let words: Vec<&str> = line.split_whitespace().collect();
    let number = |key| after(&words, key).map(|word| word.parse::<u64>().expect(word));
    match (words.first().copied(), EngineLine::read(line)) {
      (Some("info"), EngineLine::Info(info)) => {
        infos += 1;
        assert_eq!(info.depth.map(u64::from), number("depth"), "{line}");
        assert_eq!(
          info.selective_depth.map(u64::from),
          number("seldepth"),
          "{line}"
        );
        assert_eq!(info.multipv.map(u64::from), number("multipv"), "{line}");
        assert_eq!(info.nodes, number("nodes"), "{line}");
        assert_eq!(info.nodes_per_second, number("nps"), "{line}");
        assert_eq!(info.hash_full.map(u64::from), number("hashfull"), "{line}");
        assert_eq!(info.elapsed_ms, number("time"), "{line}");
        let score = after(&words, "cp")
          .map(|cp| Score::Centipawns(cp.parse().expect(cp)))
          .or_else(|| after(&words, "mate").map(|mate| Score::Mate(mate.parse().expect(mate))));
        assert_eq!(info.score, score, "{line}");
        let bound = match (words.contains(&"lowerbound"), words.contains(&"upperbound")) {
          (true, _) => ScoreBound::Lower,
          (_, true) => ScoreBound::Upper,
          _ => ScoreBound::Exact,
        };
        assert_eq!(info.bound, bound, "{line}");
        let odds = words.iter().position(|word| *word == "wdl").map(|at| {
          let part = |offset: usize| words[at + offset].parse().expect(line);
          Wdl {
            win: part(1),
            draw: part(2),
            loss: part(3),
          }
        });
        assert_eq!(info.wdl, odds, "{line}");
        let pv: Vec<Move> = words
          .iter()
          .skip_while(|word| **word != "pv")
          .skip(1)
          .map(|word| mv(word))
          .collect();
        assert_eq!(info.pv, pv, "{line}");
        bounds += usize::from(info.bound != ScoreBound::Exact);
        mates += usize::from(matches!(info.score, Some(Score::Mate(_))));
        third += usize::from(info.multipv == Some(3));
      }
      (Some("bestmove"), EngineLine::BestMove { best, ponder }) => {
        bests += 1;
        let said = words.get(1).copied().expect(line);
        let expected = (said != "(none)").then(|| mv(said));
        none += usize::from(expected.is_none());
        assert_eq!(best, Ok(expected), "{line}");
        assert_eq!(ponder, after(&words, "ponder").map(mv), "{line}");
      }
      (Some("id"), EngineLine::Name(name)) => assert_eq!(format!("id name {name}"), *line),
      (Some("id"), EngineLine::Author(author)) => {
        assert_eq!(format!("id author {author}"), *line);
      }
      (Some("uciok"), read) => assert_eq!(read, EngineLine::UciOk),
      (Some("readyok"), read) => assert_eq!(read, EngineLine::ReadyOk),
      (Some("option"), EngineLine::Offered(offered)) => {
        options += 1;
        // The name runs to the word `type`, and the kind is the word after it.
        let (name, rest) = line
          .strip_prefix("option name ")
          .and_then(|rest| rest.split_once(" type "))
          .expect(line);
        assert_eq!(offered.name, name, "{line}");
        let whole = |key| after(&words, key).map(|word| word.parse::<i64>().expect(word));
        let kind = match rest.split_whitespace().next() {
          Some("spin") => OfferedKind::Spin {
            default: whole("default"),
            min: whole("min"),
            max: whole("max"),
          },
          Some("check") => OfferedKind::Check {
            default: after(&words, "default").map(|word| word == "true"),
          },
          Some("button") => OfferedKind::Button,
          Some("string") => OfferedKind::Text {
            default: rest.split_once("default ").map(|(_, text)| text.to_owned()),
          },
          other => panic!("{other:?} in {line}"),
        };
        assert_eq!(offered.kind, kind, "{line}");
      }
      // The engine's greeting, an empty line, what it says of its network, and its
      // complaint about an option it does not have.
      (first, read) => {
        assert_eq!(read, EngineLine::Other, "{line}");
        assert!(
          matches!(first, None | Some("Stockfish"))
            || line.starts_with("info string ")
            || line.starts_with("No such option: "),
          "{line}"
        );
      }
    }
  }
  // The recording has each thing the reader is there for, so each was looked at above.
  assert!(
    infos > 100 && bests >= 14,
    "{infos} info lines, {bests} best moves"
  );
  assert!(bounds > 0 && mates > 0 && none == 2 && third > 0);
  // Thirteen options, said once in each conversation that has the engine's greeting.
  assert!(options >= 13 && options % 13 == 0, "{options} options");
}

/// Words an engine's line is made of, and some it is not.
const WORDS: [&str; 44] = [
  "info",
  "depth",
  "seldepth",
  "multipv",
  "score",
  "cp",
  "mate",
  "lowerbound",
  "upperbound",
  "wdl",
  "nodes",
  "nps",
  "hashfull",
  "tbhits",
  "time",
  "pv",
  "string",
  "bestmove",
  "ponder",
  "(none)",
  "0000",
  "id",
  "name",
  "author",
  "uciok",
  "readyok",
  "option",
  "type",
  "spin",
  "check",
  "combo",
  "button",
  "default",
  "min",
  "max",
  "var",
  "e2e4",
  "a7a8q",
  "g1h1",
  "12",
  "-3",
  "99999999999999999999",
  "é",
  "",
];

proptest! {
  /// Whatever an engine writes, in whatever order, the reader gives a line back.
  #[test]
  fn no_line_makes_the_reader_panic(
    words in prop::collection::vec(prop::sample::select(WORDS.to_vec()), 0..24),
    text in ".*",
  ) {
    EngineLine::read(&words.join(" "));
    EngineLine::read(&text);
    EngineLine::read(&format!("info {text}"));
    EngineLine::read(&format!("bestmove {text}"));
    EngineLine::read(&format!("option name {text}"));
    EngineLine::read(&format!("option name Hash type spin default {text}"));
  }
}

/// Start 425, in which each side's king stands beside its rook, with moves played.
fn game(moves: &str) -> Game {
  let id = ScharnaglId::try_from(425).expect("a start");
  let mut game = Game::new(Position::start(id));
  for text in moves.split_whitespace() {
    assert!(game.play(mv(text)).is_ok(), "{text}");
  }
  game
}

#[test]
fn a_game_is_told_to_an_engine_from_its_start_with_every_move_that_stands() {
  let start = "position fen rnqbbnkr/pppppppp/8/8/8/8/PPPPPPPP/RNQBBNKR w HAha - 0 1";
  assert_eq!(game("").uci_position(), start);
  let told = game("f1g3 f8g6").uci_position();
  assert_eq!(told, format!("{start} moves f1g3 f8g6"));
  // It is, to the letter, what Stockfish was sent when the conversations were recorded.
  assert!(sent("to-a-depth").contains(&told));
  // A castle goes as the king's square and then its rook's, which is how the engine has it.
  let mut castled = game("f1g3 f8g6 g1h1");
  assert_eq!(
    castled.uci_position(),
    format!("{start} moves f1g3 f8g6 g1h1")
  );
  // A move that was taken back is no part of the game the engine is told.
  assert!(castled.undo());
  assert_eq!(castled.uci_position(), told);
}

#[test]
fn an_earlier_position_of_a_game_is_told_the_same_way() {
  let start = "position fen rnqbbnkr/pppppppp/8/8/8/8/PPPPPPPP/RNQBBNKR w HAha - 0 1";
  let mut game = game("f1g3 f8g6 g1h1");
  assert_eq!(game.uci_position_at(0).as_deref(), Some(start));
  let after_one = game.uci_position_at(1).expect("the first ply");
  assert_eq!(after_one, format!("{start} moves f1g3"));
  assert!(sent("black-to-move").contains(&after_one));
  assert_eq!(game.uci_position_at(3), Some(game.uci_position()));
  assert_eq!(game.uci_position_at(4), None);
  // A move taken back is out of reach until it is played again.
  assert!(game.undo());
  assert_eq!(game.uci_position_at(3), None);
}

#[test]
fn a_game_that_starts_with_black_to_move_is_told_from_where_it_starts() {
  let mut game = Game::new(
    "4k3/8/8/8/8/8/8/4K2R b H - 0 7"
      .parse()
      .expect("a position"),
  );
  assert!(game.play(mv("e8d8")).is_ok());
  assert_eq!(
    game.uci_position(),
    "position fen 4k3/8/8/8/8/8/8/4K2R b H - 0 7 moves e8d8"
  );
}

/// A limit, which it has to be.
fn limit(depth: Option<u32>, nodes: Option<u64>, move_time: Option<u64>) -> Limit {
  Limit::new(depth, nodes, move_time).expect("a limit")
}

#[test]
fn a_limit_is_written_as_stockfish_was_told_it() {
  let several = "a-session-with-several-limits";
  for (limit, conversation, line) in [
    (limit(Some(12), None, None), "to-a-depth", "go depth 12"),
    (
      limit(None, Some(20_000), None),
      "to-a-count-of-nodes",
      "go nodes 20000",
    ),
    (
      limit(None, None, Some(200)),
      "for-a-time",
      "go movetime 200",
    ),
    // Several at once, which Stockfish took together and ended at the first one reached.
    (
      limit(Some(6), None, Some(10_000)),
      several,
      "go depth 6 movetime 10000",
    ),
    (
      limit(Some(40), None, Some(300)),
      several,
      "go depth 40 movetime 300",
    ),
    (
      limit(Some(40), Some(20_000), None),
      several,
      "go depth 40 nodes 20000",
    ),
    (
      limit(Some(12), Some(2_000_000), Some(10_000)),
      several,
      "go depth 12 nodes 2000000 movetime 10000",
    ),
  ] {
    assert_eq!(limit.go(), line);
    assert!(sent(conversation).contains(&line.to_owned()), "{line}");
  }
  // The one pair the recording does not have.
  assert_eq!(
    limit(None, Some(5000), Some(250)).go(),
    "go nodes 5000 movetime 250"
  );
}

#[test]
fn a_search_has_to_have_something_that_ends_it() {
  // With no limit an engine searches until it is told to stop.
  assert_eq!(Limit::new(None, None, None), Err(LimitError::NoLimit));
  // And nothing is no limit to it. Sent `go depth 0`, `go nodes 0` or `go movetime 0`,
  // Stockfish searched on until it was stopped. So a nought is refused wherever it is,
  // beside a limit that would end the search as well as alone.
  for (depth, nodes, move_time) in [
    (Some(0), None, None),
    (None, Some(0), None),
    (None, None, Some(0)),
    (Some(6), Some(0), None),
    (Some(0), None, Some(300)),
    (Some(6), Some(900), Some(0)),
  ] {
    assert_eq!(
      Limit::new(depth, nodes, move_time),
      Err(LimitError::Zero),
      "{depth:?} {nodes:?} {move_time:?}"
    );
  }
}

#[test]
fn the_options_are_written_whole_and_as_stockfish_took_them() {
  // Every option is written every time, so that what the engine is set to is what these say
  // and owes nothing to what it was set to before.
  assert_eq!(
    EngineOptions::default().commands(),
    [
      "setoption name UCI_Chess960 value true",
      "setoption name Threads value 1",
      "setoption name Hash value 16",
      "setoption name MultiPV value 1",
      "setoption name UCI_ShowWDL value false",
      "setoption name Skill Level value 20",
      "setoption name UCI_LimitStrength value false",
    ]
  );
  // These two lists were sent to Stockfish as they are, and it searched without complaint.
  let odds = EngineOptions {
    wdl: true,
    ..EngineOptions::default()
  };
  assert_eq!(odds.commands(), sent("every-option")[..7]);
  let limited = EngineOptions {
    elo: Some(1500),
    ..odds.clone()
  };
  assert_eq!(limited.commands(), sent("limited-strength")[..8]);
  // Each of the rest, with a value that is not the one it starts with.
  let other = EngineOptions {
    threads: 4,
    hash_mb: 256,
    lines: 3,
    wdl: false,
    skill_level: 5,
    elo: None,
    tablebases: Some("/tablebases".to_owned()),
  };
  assert_eq!(
    other.commands(),
    [
      "setoption name UCI_Chess960 value true",
      "setoption name Threads value 4",
      "setoption name Hash value 256",
      "setoption name MultiPV value 3",
      "setoption name UCI_ShowWDL value false",
      "setoption name Skill Level value 5",
      "setoption name UCI_LimitStrength value false",
      "setoption name SyzygyPath value /tablebases",
    ]
  );
  // With both of the two that are not always written, the rating comes first.
  let both = EngineOptions {
    elo: Some(1500),
    ..other.clone()
  };
  assert_eq!(
    both.commands()[6..],
    [
      "setoption name UCI_LimitStrength value true",
      "setoption name UCI_Elo value 1500",
      "setoption name SyzygyPath value /tablebases",
    ]
  );
  assert!(sent("three-lines").contains(&"setoption name MultiPV value 3".to_owned()));
  assert!(
    sent("an-option-the-engine-does-not-have")
      .contains(&"setoption name SyzygyPath value /tablebases".to_owned())
  );
}

#[test]
fn the_options_an_engine_starts_with_are_the_ones_stockfish_starts_with() {
  // Stockfish says what options it has, and what each is before anyone sets it:
  // `option name Skill Level type spin default 20 min 0 max 20`.
  let offered: Vec<(String, String)> = recorded()
    .into_iter()
    .flat_map(|(_, said)| said)
    .filter(|said| !said.sent)
    .filter_map(|said| {
      let rest = said.text.strip_prefix("option name ")?;
      let (name, rest) = rest.split_once(" type ")?;
      let (_, rest) = rest.split_once("default ")?;
      let value = rest.split_whitespace().next()?;
      Some((name.to_owned(), value.to_owned()))
    })
    .collect();
  assert!(offered.len() > 8, "{offered:?}");
  for command in EngineOptions::default().commands() {
    let (name, value) = command
      .strip_prefix("setoption name ")
      .and_then(|rest| rest.split_once(" value "))
      .expect("a command that sets an option");
    // The one option that is never as the engine starts: without it a castle is written
    // another way, which is no move here.
    let expected = if name == "UCI_Chess960" {
      "false"
    } else {
      value
    };
    assert!(
      offered.contains(&(name.to_owned(), expected.to_owned())),
      "{name} starts as {value} here, and Stockfish offers {offered:?}"
    );
  }
}

/// What Stockfish 19 says it can be set to, as recorded: the first it said so.
fn offered_by_stockfish() -> Vec<OfferedOption> {
  let lines = written_by_the_engine();
  let offered: Vec<OfferedOption> = lines
    .iter()
    .skip_while(|line| !line.starts_with("option "))
    .take_while(|line| line.starts_with("option "))
    .map(|line| offered(line))
    .collect();
  assert_eq!(offered.len(), 13);
  offered
}

fn out_of_range(option: &str, value: i64, min: i64, max: i64) -> OptionError {
  OptionError::OutOfRange {
    option: option.to_owned(),
    value,
    min: Some(min),
    max: Some(max),
  }
}

fn not_offered(option: &str) -> OptionError {
  OptionError::NotOffered {
    option: option.to_owned(),
  }
}

#[test]
fn options_fit_an_engine_that_offers_each_with_a_value_it_takes() {
  let offered = offered_by_stockfish();
  let default = EngineOptions::default;
  assert_eq!(default().fit(&offered), Ok(()));
  // Each at the end of what Stockfish says it takes.
  let utmost = EngineOptions {
    threads: 1,
    hash_mb: 33_554_432,
    lines: 256,
    wdl: true,
    skill_level: 0,
    elo: Some(3190),
    tablebases: None,
  };
  assert_eq!(utmost.fit(&offered), Ok(()));
  assert_eq!(
    EngineOptions {
      hash_mb: 1,
      elo: Some(1320),
      ..default()
    }
    .fit(&offered),
    Ok(())
  );
  // And each one step past it, or not offered at all. Stockfish says nothing when it is
  // sent such a value, as recorded, so nothing else would notice.
  for (options, error) in [
    (
      EngineOptions {
        threads: 64,
        ..default()
      },
      out_of_range("Threads", 64, 1, 1),
    ),
    (
      EngineOptions {
        threads: 0,
        ..default()
      },
      out_of_range("Threads", 0, 1, 1),
    ),
    (
      EngineOptions {
        hash_mb: 0,
        ..default()
      },
      out_of_range("Hash", 0, 1, 33_554_432),
    ),
    (
      EngineOptions {
        hash_mb: 33_554_433,
        ..default()
      },
      out_of_range("Hash", 33_554_433, 1, 33_554_432),
    ),
    (
      EngineOptions {
        lines: 0,
        ..default()
      },
      out_of_range("MultiPV", 0, 1, 256),
    ),
    (
      EngineOptions {
        lines: 257,
        ..default()
      },
      out_of_range("MultiPV", 257, 1, 256),
    ),
    (
      EngineOptions {
        skill_level: 21,
        ..default()
      },
      out_of_range("Skill Level", 21, 0, 20),
    ),
    (
      EngineOptions {
        elo: Some(1319),
        ..default()
      },
      out_of_range("UCI_Elo", 1319, 1320, 3190),
    ),
    (
      EngineOptions {
        elo: Some(3191),
        ..default()
      },
      out_of_range("UCI_Elo", 3191, 1320, 3190),
    ),
    (
      EngineOptions {
        tablebases: Some("/tablebases".to_owned()),
        ..default()
      },
      not_offered("SyzygyPath"),
    ),
    // With more than one thing wrong, the first in the order the options are written.
    (
      EngineOptions {
        threads: 64,
        lines: 0,
        tablebases: Some("/tablebases".to_owned()),
        ..default()
      },
      out_of_range("Threads", 64, 1, 1),
    ),
  ] {
    assert_eq!(options.fit(&offered), Err(error), "{options:?}");
  }
}

#[test]
fn no_options_fit_an_engine_that_does_not_play_chess960() {
  let chess960 = |offered: &OfferedOption| offered.name == "UCI_Chess960";
  let mut offered = offered_by_stockfish();
  // Offered as a number and not as a switch, it is not what is asked for.
  let at = offered.iter().position(chess960).expect("it is offered");
  offered[at].kind = OfferedKind::Spin {
    default: Some(0),
    min: Some(0),
    max: Some(1),
  };
  assert_eq!(
    EngineOptions::default().fit(&offered),
    Err(not_offered("UCI_Chess960"))
  );
  // Not offered at all.
  offered.remove(at);
  assert_eq!(
    EngineOptions::default().fit(&offered),
    Err(not_offered("UCI_Chess960"))
  );
  // An engine that says nothing of what it can be set to: Chess960 is the first thing
  // asked of it.
  assert_eq!(
    EngineOptions {
      threads: 64,
      ..EngineOptions::default()
    }
    .fit(&[]),
    Err(not_offered("UCI_Chess960"))
  );
}

#[test]
fn an_option_is_known_by_its_name_in_any_case_and_a_range_may_be_open() {
  // The protocol has an option's name mean the same in capitals or without.
  let mut offered = offered_by_stockfish();
  for offer in &mut offered {
    offer.name = offer.name.to_lowercase();
  }
  assert_eq!(EngineOptions::default().fit(&offered), Ok(()));
  // An engine that gives one end of a range, or neither, takes anything at the other.
  let threads = |kind| {
    let mut offered = offered_by_stockfish();
    offered[0] = OfferedOption {
      name: "Threads".to_owned(),
      kind,
    };
    move |threads| {
      EngineOptions {
        threads,
        ..EngineOptions::default()
      }
      .fit(&offered)
    }
  };
  let up_to_eight = threads(OfferedKind::Spin {
    default: None,
    min: None,
    max: Some(8),
  });
  assert_eq!(up_to_eight(8), Ok(()));
  assert_eq!(
    up_to_eight(9),
    Err(OptionError::OutOfRange {
      option: "Threads".to_owned(),
      value: 9,
      min: None,
      max: Some(8),
    })
  );
  let any = threads(OfferedKind::Spin {
    default: None,
    min: None,
    max: None,
  });
  assert_eq!(any(512), Ok(()));
}
