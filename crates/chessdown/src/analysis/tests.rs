use super::*;
use crate::castling::Wing;
use crate::described::MoveKind;
use crate::error::IllegalMove;
use crate::start::ScharnaglId;
use crate::testing::{at, recorded};
use crate::uci::EngineLine;

fn read(fen: &str) -> Position {
  fen.parse().expect(fen)
}

fn mv(text: &str) -> Move {
  text.parse().expect(text)
}

/// The line as an `info` line, which it has to be.
fn info(line: &str) -> Info {
  match EngineLine::read(line) {
    EngineLine::Info(info) => info,
    other => panic!("{line:?} was read as {other:?}"),
  }
}

/// Start 425 with moves played: the position Stockfish was asked about in the recording.
fn after(moves: &str) -> Position {
  let id = ScharnaglId::try_from(425).expect("a start");
  moves
    .split_whitespace()
    .fold(Position::start(id), |position, text| {
      position.play(mv(text)).expect(text)
    })
}

fn sans(line: &[Described]) -> Vec<&str> {
  line.iter().map(|told| told.san.as_str()).collect()
}

/// What an engine found in a position, from one of its lines and its best move.
fn found(position: &Position, line: &str, best: Option<&str>) -> Analysis {
  Analysis::new(position, &info(line), best.map(mv)).expect(line)
}

#[test]
fn what_an_engine_found_is_told_against_the_position() {
  // As Stockfish 19 wrote it, for White to move.
  let position = after("f1g3 f8g6");
  let analysis = found(
    &position,
    "info depth 6 seldepth 8 multipv 2 score cp 30 wdl 58 936 6 nodes 6366 nps 1273200 hashfull 1 \
     time 5 pv d2d4 e7e6 e2e4 d7d6 g1h1",
    Some("d2d4"),
  );
  assert_eq!(analysis.depth, Some(6));
  assert_eq!(analysis.selective_depth, Some(8));
  assert_eq!(analysis.evaluation, Some(Evaluation::Centipawns(30)));
  assert_eq!(analysis.bound, ScoreBound::Exact);
  assert_eq!(
    analysis.odds,
    Some(Odds {
      white: 58,
      draw: 936,
      black: 6
    })
  );
  assert_eq!(analysis.nodes, Some(6366));
  assert_eq!(analysis.nodes_per_second, Some(1_273_200));
  assert_eq!(analysis.hash_full, Some(1));
  assert_eq!(analysis.tablebase_hits, None);
  assert_eq!(analysis.elapsed_ms, Some(5));
  // The engine recorded reads no tablebases and so never counts a hit. One that does says so
  // with `tbhits`, as the protocol has it.
  assert_eq!(
    found(&position, "info depth 5 tbhits 3 nodes 10", None).tablebase_hits,
    Some(3)
  );

  // The move it would play, and the line it expects, each told in full.
  assert_eq!(
    analysis.best,
    Some(position.describe(mv("d2d4")).expect("d2d4"))
  );
  assert_eq!(sans(&analysis.line), ["d4", "e6", "e4", "d6", "O-O"]);
  assert_eq!(
    analysis.line[4].kind,
    MoveKind::Castle {
      wing: Wing::King,
      king_to: at("g1"),
      rook_from: at("h1"),
      rook_to: at("f1"),
    }
  );
  // And the line as the engine wrote it.
  assert_eq!(
    analysis.line_uci,
    ["d2d4", "e7e6", "e2e4", "d7d6", "g1h1"].map(mv)
  );
}

#[test]
fn a_score_and_the_odds_are_turned_to_whites_side() {
  // With Black to move Stockfish gave Black's score, and Black's odds.
  let analysis = found(
    &after("f1g3"),
    "info depth 8 seldepth 9 multipv 1 score cp -20 wdl 8 952 40 nodes 5385 nps 538500 hashfull 0 \
     time 10 pv h7h5 h2h4 c7c5 c2c4 b8c6 e2e3 e7e6 g3h5",
    Some("h7h5"),
  );
  assert_eq!(analysis.evaluation, Some(Evaluation::Centipawns(20)));
  assert_eq!(
    analysis.odds,
    Some(Odds {
      white: 40,
      draw: 952,
      black: 8
    })
  );
  // The line is Black's first, and is told as the game would write it.
  assert_eq!(
    sans(&analysis.line),
    ["h5", "h4", "c5", "c4", "Nc6", "e3", "e6", "Nxh5"]
  );
  assert_eq!(analysis.best.map(|best| best.san), Some("h5".to_owned()));
}

#[test]
fn a_mate_says_who_mates_and_in_how_many_moves() {
  let white = |moves| Evaluation::Mate {
    winner: Color::White,
    moves,
  };
  let black = |moves| Evaluation::Mate {
    winner: Color::Black,
    moves,
  };
  for (fen, score, expected) in [
    // As Stockfish gave them. White mates in one, and White is to be mated in one.
    ("6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1", "mate 1", white(1)),
    (
      "brkbn1rn/pppppp1p/7q/8/3PP1p1/6N1/PPP2PPP/BRKBNQR1 w GBgb - 2 4",
      "mate -1",
      black(1),
    ),
    // Black mates in one.
    ("r3k3/8/8/8/8/8/5PPP/6K1 b - - 0 1", "mate 1", black(1)),
    // The side to move is mated already: Black, and then White.
    ("R5k1/5ppp/8/8/8/8/8/4K3 b - - 1 1", "mate 0", white(0)),
    (
      "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3",
      "mate 0",
      black(0),
    ),
    // By what the protocol says a score less than zero is: Black is to be mated in three.
    ("r3k3/8/8/8/8/8/5PPP/6K1 b - - 0 1", "mate -3", white(3)),
  ] {
    let analysis = found(&read(fen), &format!("info depth 6 score {score}"), None);
    assert_eq!(analysis.evaluation, Some(expected), "{score} in {fen}");
  }
  // A mate's odds are the winner's, whoever was to move.
  let odds = |fen, line| found(&read(fen), line, None).odds;
  assert_eq!(
    odds(
      "6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1",
      "info depth 6 score mate 1 wdl 1000 0 0"
    ),
    Some(Odds {
      white: 1000,
      draw: 0,
      black: 0
    })
  );
  assert_eq!(
    odds(
      "r3k3/8/8/8/8/8/5PPP/6K1 b - - 0 1",
      "info depth 6 score mate 1 wdl 1000 0 0"
    ),
    Some(Odds {
      white: 0,
      draw: 0,
      black: 1000
    })
  );
}

#[test]
fn a_bound_is_turned_with_the_score() {
  // White to move, as Stockfish wrote it: White's score is at most this.
  let white = found(
    &read("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w HAha - 0 1"),
    "info depth 13 seldepth 23 multipv 1 score cp -227 upperbound wdl 0 6 994 nodes 69870 nps \
     767802 hashfull 27 time 91 pv d5e6 a6e2",
    Some("d5e6"),
  );
  assert_eq!(white.evaluation, Some(Evaluation::Centipawns(-227)));
  assert_eq!(white.bound, ScoreBound::Upper);
  // Black to move: a score that is at least 24 for Black is at most -24 for White.
  let black = after("f1g3");
  for (said, bound) in [
    ("score cp 24 lowerbound", ScoreBound::Upper),
    ("score cp 24 upperbound", ScoreBound::Lower),
    ("score cp 24", ScoreBound::Exact),
  ] {
    let analysis = found(&black, &format!("info depth 9 {said}"), None);
    assert_eq!(
      analysis.evaluation,
      Some(Evaluation::Centipawns(-24)),
      "{said}"
    );
    assert_eq!(analysis.bound, bound, "{said}");
  }
}

#[test]
fn the_move_an_engine_would_play_need_not_begin_the_line_it_expects() {
  // Stockfish held to an Elo of 1500, as recorded: it reports the line it thinks best, and
  // then plays another move on purpose.
  let analysis = found(
    &after("f1g3 f8g6"),
    "info depth 6 seldepth 8 multipv 1 score cp 47 wdl 107 890 3 nodes 5529 nps 1105800 hashfull 0 \
     time 5 pv d2d4 d7d6 h2h4 h7h5 c2c4 b8d7 b1c3",
    Some("d2d3"),
  );
  assert_eq!(analysis.best.map(|best| best.san), Some("d3".to_owned()));
  assert_eq!(
    sans(&analysis.line),
    ["d4", "d6", "h4", "h5", "c4", "Nd7", "Nc3"]
  );
}

#[test]
fn a_side_with_no_move_has_no_best_move_and_no_line() {
  let analysis = found(
    &read("R5k1/5ppp/8/8/8/8/8/4K3 b - - 1 1"),
    "info depth 0 score mate 0",
    None,
  );
  assert_eq!(analysis.best, None);
  assert!(analysis.line.is_empty());
  assert!(analysis.line_uci.is_empty());
  assert_eq!(analysis.depth, Some(0));
}

#[test]
fn a_best_move_that_cannot_be_played_is_no_analysis() {
  // An answer for some other position. What it says of this one is not to be trusted.
  let position = after("f1g3 f8g6");
  assert_eq!(
    Analysis::new(
      &position,
      &info("info depth 6 score cp 30 pv d2d4"),
      Some(mv("e7e5"))
    ),
    Err(IllegalMove(mv("e7e5")))
  );
}

#[test]
fn a_line_that_stops_being_legal_is_kept_as_far_as_it_went() {
  let analysis = found(
    &Position::start(ScharnaglId::STANDARD),
    "info depth 3 score cp 10 pv e2e4 e2e4 e7e5",
    Some("e2e4"),
  );
  assert_eq!(sans(&analysis.line), ["e4"]);
  // The engine's own line is kept whole, so where it stopped is the length of what was told.
  assert_eq!(analysis.line_uci, ["e2e4", "e2e4", "e7e5"].map(mv));
}

#[test]
fn a_pawn_that_becomes_a_piece_in_the_line_is_told_as_one() {
  let analysis = found(
    &read("1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1"),
    "info depth 7 seldepth 9 multipv 1 score cp 472 wdl 1000 0 0 nodes 1227 nps 1227000 hashfull \
     0 time 1 pv a7b8r e8f7 b8b2",
    Some("a7b8r"),
  );
  assert_eq!(sans(&analysis.line), ["axb8=R+", "Kf7", "Rb2"]);
}

/// The position a recorded `position` line names, worked out here and not by the writer: its
/// FEN read, and its moves played.
fn asked_about(line: &str) -> Position {
  let rest = line.strip_prefix("position fen ").expect(line);
  let (fen, moves) = rest.split_once(" moves ").unwrap_or((rest, ""));
  moves.split_whitespace().fold(read(fen), |position, text| {
    position.play(mv(text)).expect(text)
  })
}

#[test]
fn every_line_stockfish_wrote_can_be_played_where_it_was_asked() {
  let (mut infos, mut bests, mut black_to_move) = (0, 0, 0);
  for (name, said) in recorded() {
    let mut position = None;
    for said in said {
      if said.sent {
        if said.text.starts_with("position ") {
          position = Some(asked_about(&said.text));
        }
        continue;
      }
      match EngineLine::read(&said.text) {
        EngineLine::Info(info) => {
          let position = position.as_ref().expect("a position before a search");
          let analysis = Analysis::new(position, &info, None).expect(&said.text);
          // An engine's line is legal from first to last in the position it was asked about.
          assert_eq!(analysis.line.len(), info.pv.len(), "{name}: {}", said.text);
          assert_eq!(analysis.line_uci, info.pv);
          // The score is the engine's for White to move, and its opposite for Black.
          let turned = match (info.score, position.turn()) {
            (Some(Score::Centipawns(cp)), Color::White) => Some(Evaluation::Centipawns(cp)),
            (Some(Score::Centipawns(cp)), Color::Black) => Some(Evaluation::Centipawns(-cp)),
            _ => analysis.evaluation,
          };
          assert_eq!(analysis.evaluation, turned, "{name}: {}", said.text);
          infos += 1;
          black_to_move += usize::from(position.turn() == Color::Black);
        }
        EngineLine::BestMove { best, ponder } => {
          let position = position.as_ref().expect("a position before a search");
          if let Some(best) = best.expect(&said.text) {
            let told = position.describe(best).expect(&said.text);
            // The reply it expects can be played after it.
            if let Some(ponder) = ponder {
              assert!(told.after.describe(ponder).is_ok(), "{name}: {}", said.text);
            }
          }
          bests += 1;
        }
        _ => {}
      }
    }
  }
  assert!(
    infos > 150 && bests >= 18,
    "{infos} lines, {bests} best moves"
  );
  assert!(black_to_move > 0);
}
