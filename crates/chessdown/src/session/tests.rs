use std::collections::{BTreeMap, BTreeSet, VecDeque};

use proptest::prelude::*;

use super::*;
use crate::analysis::{Analysis, Evaluation};
use crate::described::Described;
use crate::error::OptionError;
use crate::game::{DrawReason, Game, Status};
use crate::moves::Move;
use crate::piece::Color;
use crate::position::Position;
use crate::testing::{Line, ScriptedAsk, conversations, fields};
use crate::uci::{EngineLine, EngineOptions, Info, Limit, OfferedKind, OfferedOption, ScoreBound};

/// Start 425, which the recorded conversations are mostly about.
const START: &str = "rnqbbnkr/pppppppp/8/8/8/8/PPPPPPPP/RNQBBNKR w HAha - 0 1";
/// A position with much to search, White to move.
const BUSY: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w HAha - 0 1";
const MATE_IN_ONE: &str = "6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1";
/// Black is mated.
const MATED: &str = "R5k1/5ppp/8/8/8/8/8/4K3 b - - 1 1";
/// Black is stalemated.
const STALEMATED: &str = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";
const STANDARD: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1";

/// Who Stockfish says it is, in every recording.
const NAME: &str = "Stockfish 19 WASM";
const AUTHOR: &str = "the Stockfish developers (see AUTHORS file)";

/// What an engine nobody has set is told, as Stockfish was sent it.
const SET: [&str; 7] = [
  "setoption name UCI_Chess960 value true",
  "setoption name Threads value 1",
  "setoption name Hash value 16",
  "setoption name MultiPV value 1",
  "setoption name UCI_ShowWDL value false",
  "setoption name Skill Level value 20",
  "setoption name UCI_LimitStrength value false",
];

/// What Stockfish 19 says it can be set to, as it wrote it in every recording.
const OFFERED: [&str; 13] = [
  "option name Threads type spin default 1 min 1 max 1",
  "option name Hash type spin default 16 min 1 max 33554432",
  "option name Clear Hash type button",
  "option name Ponder type check default false",
  "option name MultiPV type spin default 1 min 1 max 256",
  "option name Skill Level type spin default 20 min 0 max 20",
  "option name Move Overhead type spin default 10 min 0 max 5000",
  "option name nodestime type spin default 0 min 0 max 10000",
  "option name UCI_Chess960 type check default false",
  "option name UCI_LimitStrength type check default false",
  "option name UCI_Elo type spin default 1320 min 1320 max 3190",
  "option name UCI_ShowWDL type check default false",
  "option name EvalFile type string default nn-1a298aa575a0.nnue",
];

/// The same, as a session is to hand it out. Written here by hand, and not read.
fn offered() -> Vec<OfferedOption> {
  let offer = |name: &str, kind| OfferedOption {
    name: name.to_owned(),
    kind,
  };
  let spin = |default, min, max| OfferedKind::Spin {
    default: Some(default),
    min: Some(min),
    max: Some(max),
  };
  let off = OfferedKind::Check {
    default: Some(false),
  };
  vec![
    offer("Threads", spin(1, 1, 1)),
    offer("Hash", spin(16, 1, 33_554_432)),
    offer("Clear Hash", OfferedKind::Button),
    offer("Ponder", off.clone()),
    offer("MultiPV", spin(1, 1, 256)),
    offer("Skill Level", spin(20, 0, 20)),
    offer("Move Overhead", spin(10, 0, 5000)),
    offer("nodestime", spin(0, 0, 10_000)),
    offer("UCI_Chess960", off.clone()),
    offer("UCI_LimitStrength", off.clone()),
    offer("UCI_Elo", spin(1320, 1320, 3190)),
    offer("UCI_ShowWDL", off),
    offer(
      "EvalFile",
      OfferedKind::Text {
        default: Some("nn-1a298aa575a0.nnue".to_owned()),
      },
    ),
  ]
}

/// Has a session hear what Stockfish says it can be set to.
fn offer(session: &mut Session) {
  for line in OFFERED {
    assert_eq!(session.read(line), NOTHING, "{line}");
  }
}

/// A limit, which it has to be.
fn limit(depth: Option<u32>, nodes: Option<u64>, move_time: Option<u64>) -> Limit {
  Limit::new(depth, nodes, move_time).expect("a limit")
}

const NOTHING: [SessionOutput; 0] = [];

fn read(fen: &str) -> Position {
  fen.parse().expect(fen)
}

fn mv(text: &str) -> Move {
  text.parse().expect(text)
}

/// A game from a FEN with moves played.
fn game(fen: &str, moves: &str) -> Game {
  let mut game = Game::new(read(fen));
  for text in moves.split_whitespace() {
    game.play(mv(text)).expect(text);
  }
  game
}

fn info(line: &str) -> Info {
  match EngineLine::read(line) {
    EngineLine::Info(info) => info,
    other => panic!("{line:?} was read as {other:?}"),
  }
}

fn send(line: &str) -> SessionOutput {
  SessionOutput::Send(line.to_owned())
}

/// The lines among what a session answered with, in order.
fn sends(outputs: &[SessionOutput]) -> Vec<&str> {
  outputs
    .iter()
    .filter_map(|output| match output {
      SessionOutput::Send(line) => Some(line.as_str()),
      _ => None,
    })
    .collect()
}

fn sans(line: &[Described]) -> Vec<&str> {
  line.iter().map(|told| told.san.as_str()).collect()
}

/// A request about the position a game has reached, to a depth of 6, of an engine as it
/// starts.
fn request<'a>(game_id: &'a str, game: &'a Game) -> Request<'a> {
  Request {
    game_id,
    game,
    ply: None,
    limit: limit(Some(6), None, None),
    options: EngineOptions::default(),
    fresh: false,
  }
}

/// What a request about the position a game has reached says it was asked about.
fn asked(game_id: &str, game: &Game) -> Asked {
  Asked {
    game_id: game_id.to_owned(),
    revision: game.revision(),
    ply: game.ply(),
    position: *game.position(),
  }
}

fn ask(session: &mut Session, request: Request<'_>) -> (RequestId, Vec<SessionOutput>) {
  session.ask(request).expect("a position the game has")
}

/// A session whose engine has said who it is.
fn greeted() -> Session {
  let mut session = Session::new();
  assert_eq!(session.start(), [send("uci")]);
  session.read(&format!("id name {NAME}"));
  session.read(&format!("id author {AUTHOR}"));
  offer(&mut session);
  session.read("uciok");
  session
}

/// A session whose engine is searching the position a game has reached, and for which
/// request.
fn searching(game_id: &str, game: &Game) -> (Session, RequestId) {
  let mut session = greeted();
  let (first, _) = ask(&mut session, request(game_id, game));
  let outputs = session.read("readyok");
  assert_eq!(sends(&outputs).len(), 2, "{outputs:?}");
  (session, first)
}

/// The one thing a session answered with, which has to be the answer to a request.
fn answered(outputs: &[SessionOutput]) -> (RequestId, &Asked, &Answer) {
  match outputs {
    [
      SessionOutput::Answered {
        request,
        asked,
        answer,
      },
    ] => (*request, asked, answer),
    other => panic!("not one answer: {other:?}"),
  }
}

/// What an engine found, when that is the answer.
fn found(answer: &Answer) -> &Analysis {
  match answer {
    Answer::Found { analysis, .. } => analysis,
    other => panic!("nothing was found: {other:?}"),
  }
}

#[test]
fn the_engine_is_greeted_once() {
  let mut session = Session::new();
  assert_eq!(session.start(), [send("uci")]);
  assert_eq!(session.start(), NOTHING);
  // The engine says who it is and what it can be set to. None of that is answered.
  assert_eq!(session.read(&format!("id name {NAME}")), NOTHING);
  assert_eq!(session.read(&format!("id author {AUTHOR}")), NOTHING);
  offer(&mut session);
  // What it can be set to is not known until it has said all of it.
  assert!(session.offered().is_empty());
  // When it has said all of it, the caller is told: who it is, and what it can be set to,
  // in the order it said so.
  assert_eq!(
    session.read("uciok"),
    [SessionOutput::Named {
      name: Some(NAME.to_owned()),
      author: Some(AUTHOR.to_owned()),
      options: offered(),
    }]
  );
  // And the session can be asked for it from then on.
  assert_eq!(session.offered(), offered());
  // Said twice, it is heard once.
  assert_eq!(session.read("uciok"), NOTHING);
  assert_eq!(session.start(), NOTHING);
}

#[test]
fn an_engine_that_does_not_say_who_it_is_has_no_name() {
  let mut session = Session::new();
  session.start();
  offer(&mut session);
  assert_eq!(
    session.read("uciok"),
    [SessionOutput::Named {
      name: None,
      author: None,
      options: offered(),
    }]
  );
  // And what it finds is found by an engine with no name.
  let game = game(START, "f1g3 f8g6");
  ask(&mut session, request("one", &game));
  session.read("readyok");
  let outputs = session.read("bestmove d2d4");
  let (_, _, answer) = answered(&outputs);
  assert!(
    matches!(answer, Answer::Found { engine: None, .. }),
    "{answer:?}"
  );
}

#[test]
fn a_request_greets_an_engine_nobody_has_greeted_and_waits_for_it() {
  let mut session = Session::new();
  let game = game(START, "f1g3 f8g6");
  let (_, outputs) = ask(&mut session, request("one", &game));
  assert_eq!(outputs, [send("uci")]);
  // Nothing more goes until the engine has said who it is.
  assert_eq!(session.read(&format!("id name {NAME}")), NOTHING);
  offer(&mut session);
  let outputs = session.read("uciok");
  assert_eq!(
    outputs.first(),
    Some(&SessionOutput::Named {
      name: Some(NAME.to_owned()),
      author: None,
      options: offered(),
    })
  );
  let mut expected = SET.to_vec();
  expected.extend(["ucinewgame", "isready"]);
  assert_eq!(sends(&outputs), expected);
  assert_eq!(outputs.len(), 10);
}

#[test]
fn the_first_request_sets_the_engine_and_waits_until_it_is_ready() {
  let mut session = greeted();
  let game = game(START, "f1g3 f8g6");
  let (_, outputs) = ask(
    &mut session,
    Request {
      options: EngineOptions {
        wdl: true,
        ..EngineOptions::default()
      },
      ..request("one", &game)
    },
  );
  // The options whole, then a new game, then the question whether it is ready: line for
  // line what Stockfish was sent in the recording.
  assert_eq!(
    outputs,
    [
      "setoption name UCI_Chess960 value true",
      "setoption name Threads value 1",
      "setoption name Hash value 16",
      "setoption name MultiPV value 1",
      "setoption name UCI_ShowWDL value true",
      "setoption name Skill Level value 20",
      "setoption name UCI_LimitStrength value false",
      "ucinewgame",
      "isready",
    ]
    .map(send)
  );
  // The position goes only when the engine has said it is ready.
  assert_eq!(
    session.read("readyok"),
    [
      "position fen rnqbbnkr/pppppppp/8/8/8/8/PPPPPPPP/RNQBBNKR w HAha - 0 1 moves f1g3 f8g6",
      "go depth 6",
    ]
    .map(send)
  );
  assert_eq!(session.read("readyok"), NOTHING);
}

#[test]
fn only_the_engines_word_that_it_is_ready_sends_the_position() {
  // An engine that reads tablebases, which the Stockfish of the recordings does not: what
  // it offers, and this as well.
  let mut session = Session::new();
  session.start();
  offer(&mut session);
  session.read("option name SyzygyPath type string default <empty>");
  session.read("uciok");
  let game = game(START, "f1g3 f8g6");
  let (_, outputs) = ask(
    &mut session,
    Request {
      options: EngineOptions {
        tablebases: Some("/tablebases".to_owned()),
        ..EngineOptions::default()
      },
      ..request("one", &game)
    },
  );
  let mut expected = SET.to_vec();
  expected.extend([
    "setoption name SyzygyPath value /tablebases",
    "ucinewgame",
    "isready",
  ]);
  assert_eq!(sends(&outputs), expected);
  // An engine may have things to say before it is ready. Stockfish remarks there on an
  // option it does not have, as recorded. None of it is the word that it is ready.
  for line in ["No such option: Anything", "", "info string ready soon"] {
    assert_eq!(session.read(line), NOTHING, "{line:?}");
  }
  assert_eq!(sends(&session.read("readyok")).len(), 2);
}

#[test]
fn a_request_about_the_same_game_set_the_same_goes_straight_to_its_position() {
  let mut game = game(START, "f1g3 f8g6");
  let (mut session, _) = searching("one", &game);
  session.read("bestmove d2d4 ponder e7e6");
  game.play(mv("d2d4")).expect("d2d4");
  let (_, outputs) = ask(
    &mut session,
    Request {
      limit: limit(None, Some(5000), None),
      ..request("one", &game)
    },
  );
  assert_eq!(
    outputs,
    [
      "position fen rnqbbnkr/pppppppp/8/8/8/8/PPPPPPPP/RNQBBNKR w HAha - 0 1 moves f1g3 f8g6 d2d4",
      "go nodes 5000",
    ]
    .map(send)
  );
}

#[test]
fn another_game_is_a_new_game_to_the_engine() {
  let first = game(START, "f1g3 f8g6");
  let (mut session, _) = searching("one", &first);
  session.read("bestmove d2d4");
  let second = game(BUSY, "");
  let (_, outputs) = ask(&mut session, request("two", &second));
  // Set the same, so no option is sent again.
  assert_eq!(outputs, ["ucinewgame", "isready"].map(send));
  assert_eq!(
    session.read("readyok"),
    [format!("position fen {BUSY}").as_str(), "go depth 6"].map(send)
  );
  session.read("bestmove e2a6");
  // The game before it is another game again.
  let (_, outputs) = ask(&mut session, request("one", &first));
  assert_eq!(outputs, ["ucinewgame", "isready"].map(send));
}

#[test]
fn a_request_asked_afresh_has_the_engine_forget_first() {
  let game = game(START, "f1g3 f8g6");
  let (mut session, _) = searching("one", &game);
  session.read("bestmove d2d4");
  let (_, outputs) = ask(
    &mut session,
    Request {
      fresh: true,
      ..request("one", &game)
    },
  );
  assert_eq!(outputs, ["ucinewgame", "isready"].map(send));
  assert_eq!(sends(&session.read("readyok")).len(), 2);
  session.read("bestmove d2d4");
  // Asked the ordinary way after that, it goes straight to its position.
  let (_, outputs) = ask(&mut session, request("one", &game));
  assert_eq!(
    sends(&outputs),
    [
      format!("position fen {START} moves f1g3 f8g6").as_str(),
      "go depth 6"
    ]
  );
}

#[test]
fn options_that_change_are_sent_whole_and_the_engine_waited_for() {
  let game = game(START, "f1g3 f8g6");
  let (mut session, _) = searching("one", &game);
  session.read("bestmove d2d4");
  let three = EngineOptions {
    lines: 3,
    ..EngineOptions::default()
  };
  let (_, outputs) = ask(
    &mut session,
    Request {
      options: three.clone(),
      ..request("one", &game)
    },
  );
  // Every option again, and not the one that changed alone. It is the same game, so the
  // engine is not told of a new one.
  assert_eq!(
    outputs,
    [
      "setoption name UCI_Chess960 value true",
      "setoption name Threads value 1",
      "setoption name Hash value 16",
      "setoption name MultiPV value 3",
      "setoption name UCI_ShowWDL value false",
      "setoption name Skill Level value 20",
      "setoption name UCI_LimitStrength value false",
      "isready",
    ]
    .map(send)
  );
  assert_eq!(
    sends(&session.read("readyok")),
    [
      format!("position fen {START} moves f1g3 f8g6").as_str(),
      "go depth 6"
    ]
  );
  session.read("bestmove d2d4");
  // Set the same again, nothing is sent but the position.
  let (_, outputs) = ask(
    &mut session,
    Request {
      options: three,
      ..request("one", &game)
    },
  );
  assert_eq!(outputs.len(), 2);
  session.read("bestmove d2d4");
  // And set back, every option goes again.
  let (_, outputs) = ask(&mut session, request("one", &game));
  let mut expected = SET.to_vec();
  expected.push("isready");
  assert_eq!(sends(&outputs), expected);
}

#[test]
fn requests_wait_their_turn() {
  let mut game = game(START, "f1g3 f8g6");
  let mut session = greeted();
  let (first, _) = ask(&mut session, request("one", &game));
  game.play(mv("d2d4")).expect("d2d4");
  let (second, outputs) = ask(&mut session, request("one", &game));
  assert_eq!(outputs, NOTHING);
  let other = self::game(BUSY, "");
  let (third, outputs) = ask(&mut session, request("two", &other));
  assert_eq!(outputs, NOTHING);
  // They are numbered from 1 in the order they were asked.
  assert_eq!([first, second, third], [1, 2, 3].map(RequestId::from));
  assert_eq!(u32::from(third), 3);
  assert_eq!(third.to_string(), "3");

  // Ready, the engine is told the first position and no other.
  assert_eq!(
    session.read("readyok"),
    [
      format!("position fen {START} moves f1g3 f8g6").as_str(),
      "go depth 6"
    ]
    .map(send)
  );
  // The first is answered, and then the second goes: the same game, set the same.
  let outputs = session.read("bestmove d2d4 ponder e7e6");
  let (of, _, answer) = answered(&outputs[..1]);
  assert_eq!(of, first);
  assert_eq!(
    found(answer).best.as_ref().map(|best| best.mv),
    Some(mv("d2d4"))
  );
  assert_eq!(
    sends(&outputs[1..]),
    [
      format!("position fen {START} moves f1g3 f8g6 d2d4").as_str(),
      "go depth 6"
    ]
  );
  // Then the third, which is another game.
  let outputs = session.read("bestmove h7h5 ponder h2h4");
  assert_eq!(answered(&outputs[..1]).0, second);
  assert_eq!(sends(&outputs[1..]), ["ucinewgame", "isready"]);
  assert_eq!(
    session.read("readyok"),
    [format!("position fen {BUSY}").as_str(), "go depth 6"].map(send)
  );
  let outputs = session.read("bestmove e2a6");
  assert_eq!(answered(&outputs).0, third);
}

#[test]
fn every_line_of_a_search_that_has_a_score_is_told_from_whites_side() {
  // Black to move, and the line as Stockfish wrote it for this position.
  let game = game(START, "f1g3");
  let (mut session, first) = searching("one", &game);
  let line = "info depth 8 seldepth 9 multipv 1 score cp -20 wdl 8 952 40 nodes 5385 nps 538500 \
              hashfull 0 time 10 pv h7h5 h2h4 c7c5 c2c4 b8c6 e2e3 e7e6 g3h5";
  let outputs = session.read(line);
  let [
    SessionOutput::Progress {
      request,
      asked: about,
      rank,
      analysis,
    },
  ] = outputs.as_slice()
  else {
    panic!("{outputs:?}")
  };
  assert_eq!(*request, first);
  assert_eq!(*about, asked("one", &game));
  assert_eq!(*rank, 1);
  assert_eq!(analysis.evaluation, Some(Evaluation::Centipawns(20)));
  assert_eq!(analysis.bound, ScoreBound::Exact);
  assert_eq!(analysis.depth, Some(8));
  assert_eq!(
    sans(&analysis.line),
    ["h5", "h4", "c5", "c4", "Nc6", "e3", "e6", "Nxh5"]
  );
  // The move the engine will play is not known until the search ends.
  assert_eq!(analysis.best, None);

  let progress = |outputs: Vec<SessionOutput>| match <[SessionOutput; 1]>::try_from(outputs) {
    Ok([SessionOutput::Progress { rank, analysis, .. }]) => (rank, analysis),
    other => panic!("{other:?}"),
  };
  // A bound is told too, and says that it is one: at most -24 for Black is at least 24 for
  // White.
  let (rank, analysis) = progress(
    session
      .read("info depth 9 seldepth 12 multipv 1 score cp -24 upperbound nodes 9000 pv h7h5 h2h4"),
  );
  assert_eq!(
    (rank, analysis.evaluation, analysis.bound),
    (1, Some(Evaluation::Centipawns(24)), ScoreBound::Lower)
  );
  // A line that is not the engine's best says which it is.
  let (rank, analysis) =
    progress(session.read("info depth 9 seldepth 12 multipv 2 score cp -31 nodes 9100 pv c7c5"));
  assert_eq!(
    (rank, analysis.evaluation),
    (2, Some(Evaluation::Centipawns(31)))
  );
  // An engine asked for one line need not number it.
  let (rank, _) = progress(session.read("info depth 9 score cp -22 pv h7h5"));
  assert_eq!(rank, 1);

  // A line with no score is how busy the engine is, and is not told.
  for line in [
    "info depth 10 currmove h7h5 currmovenumber 1",
    "info nodes 120000 nps 800000 hashfull 12 time 150",
    "info string Network replica 1: Local memory.",
  ] {
    assert_eq!(session.read(line), NOTHING, "{line}");
  }
}

#[test]
fn a_search_is_answered_from_its_last_exact_line_with_the_move_the_engine_chose() {
  // As Stockfish wrote them when a search was stopped: its last line is only a bound.
  let game = game(BUSY, "");
  let (mut session, first) = searching("one", &game);
  let exact = "info depth 15 seldepth 26 multipv 1 score cp -226 nodes 186254 nps 789211 hashfull \
               62 time 236 pv d5e6 a6e2 c3e2 e7e6 d2f4 h8h5 e5d3 e6e4 f3e4 f6e4 e1h1 e8a8 e2g3 \
               e4g3 h2g3 d7d6 g3g4";
  for line in [
    "info depth 14 seldepth 30 multipv 1 score cp -244 nodes 158554 nps 784920 hashfull 56 time \
     202 pv d5e6 a6e2 c3e2 e7e6 d2f4 h3g2 f3g2 d7d6 e5d3 e6e4 g2e4 f6e4 f2f3 e4f6 d3b4 f6h5 e1a1",
    exact,
    "info depth 16 seldepth 26 multipv 1 score cp -218 lowerbound nodes 245147 nps 778244 \
     hashfull 83 time 315 pv d5e6 a6e2",
  ] {
    assert_eq!(session.read(line).len(), 1, "{line}");
  }
  let outputs = session.read("bestmove d5e6 ponder a6e2");
  let (of, about, answer) = answered(&outputs);
  assert_eq!(of, first);
  assert_eq!(*about, asked("one", &game));
  assert!(
    matches!(answer, Answer::Found { engine: Some(engine), .. } if engine == NAME),
    "{answer:?}"
  );
  let analysis = found(answer);
  assert_eq!(analysis.depth, Some(15));
  assert_eq!(analysis.evaluation, Some(Evaluation::Centipawns(-226)));
  assert_eq!(analysis.bound, ScoreBound::Exact);
  assert_eq!(analysis.nodes, Some(186_254));
  assert_eq!(analysis.elapsed_ms, Some(236));
  assert_eq!(
    analysis.best.as_ref().map(|best| best.san.as_str()),
    Some("dxe6")
  );
  assert_eq!(analysis.line.len(), 17);
  assert_eq!(
    *analysis,
    Analysis::new(game.position(), &info(exact), Some(mv("d5e6"))).expect("a legal move")
  );
}

#[test]
fn the_answer_is_the_engines_best_line_when_it_reports_several() {
  // The last three lines of a search for three lines, as Stockfish wrote them. The last one
  // written is its third best.
  let game = game(MATE_IN_ONE, "");
  let (mut session, _) = searching("one", &game);
  for line in [
    "info depth 5 seldepth 2 multipv 1 score mate 1 wdl 1000 0 0 nodes 1029 nps 1029000 hashfull 0 \
     time 1 pv a1a8",
    "info depth 5 seldepth 6 multipv 2 score cp 371 wdl 1000 0 0 nodes 1029 nps 1029000 hashfull 0 \
     time 1 pv e1e2 g7g5 e2e3 g8g7 e3d4",
    "info depth 5 seldepth 6 multipv 3 score cp 371 wdl 1000 0 0 nodes 1029 nps 1029000 hashfull 0 \
     time 1 pv e1d2 g7g5 d2e3 g8g7 e3d4",
  ] {
    session.read(line);
  }
  let outputs = session.read("bestmove a1a8");
  let analysis = found(answered(&outputs).2);
  assert_eq!(
    analysis.evaluation,
    Some(Evaluation::Mate {
      winner: Color::White,
      moves: 1
    })
  );
  assert_eq!(sans(&analysis.line), ["Ra8#"]);
  assert_eq!(
    analysis.best.as_ref().map(|best| best.san.as_str()),
    Some("Ra8#")
  );
}

#[test]
fn a_search_with_no_exact_line_is_answered_from_its_last_bound_and_says_so() {
  let game = game(BUSY, "");
  let (mut session, _) = searching("one", &game);
  session.read("info depth 1 seldepth 2 multipv 1 score cp -300 upperbound nodes 20 pv d5e6");
  session.read(
    "info depth 16 seldepth 26 multipv 1 score cp -218 lowerbound nodes 245147 nps 778244 hashfull \
     83 time 315 pv d5e6 a6e2",
  );
  let outputs = session.read("bestmove d5e6 ponder a6e2");
  let analysis = found(answered(&outputs).2);
  assert_eq!(analysis.evaluation, Some(Evaluation::Centipawns(-218)));
  assert_eq!(analysis.bound, ScoreBound::Lower);
  assert_eq!(analysis.depth, Some(16));
  assert_eq!(analysis.best.as_ref().map(|best| best.mv), Some(mv("d5e6")));
}

#[test]
fn a_search_that_wrote_no_line_is_answered_with_the_move_alone() {
  let mut game = game(BUSY, "");
  let (mut session, _) = searching("one", &game);
  // A first search with a line, so that there is one to carry over by mistake.
  session.read("info depth 6 seldepth 8 multipv 1 score cp -226 nodes 1388 pv d5e6 a6e2");
  session.read("bestmove d5e6");
  game.play(mv("e2a6")).expect("e2a6");
  ask(&mut session, request("one", &game));
  // A line with no score is no line to answer from.
  session.read("info depth 3 currmove h3g2 currmovenumber 1");
  let outputs = session.read("bestmove h3g2 ponder h1g1");
  let analysis = found(answered(&outputs).2);
  assert_eq!(
    *analysis,
    Analysis::new(game.position(), &Info::default(), Some(mv("h3g2"))).expect("a legal move")
  );
  assert_eq!(analysis.evaluation, None);
  assert_eq!(analysis.depth, None);
  assert!(analysis.line.is_empty());
  assert_eq!(
    analysis.best.as_ref().map(|best| best.san.as_str()),
    Some("hxg2")
  );
}

#[test]
fn a_request_taken_back_while_it_waits_its_turn_is_answered_at_once_and_never_sent() {
  let game = game(START, "f1g3 f8g6");
  let other = self::game(BUSY, "");
  let (mut session, first) = searching("one", &game);
  let (second, _) = ask(&mut session, request("two", &other));
  assert_eq!(
    session.cancel(second),
    [SessionOutput::Answered {
      request: second,
      asked: asked("two", &other),
      answer: Answer::Cancelled,
    }]
  );
  // Taken back twice, it is answered once. And a request there never was is not answered.
  assert_eq!(session.cancel(second), NOTHING);
  assert_eq!(session.cancel(RequestId::from(99)), NOTHING);
  // The search before it ends as it would have, and nothing follows it.
  let outputs = session.read("bestmove d2d4");
  assert_eq!(answered(&outputs).0, first);
  // A request that was answered is not there to take back.
  assert_eq!(session.cancel(first), NOTHING);
}

#[test]
fn a_search_taken_back_is_stopped_and_its_best_move_waited_for() {
  let mut game = game(BUSY, "");
  let (mut session, first) = searching("one", &game);
  let about = asked("one", &game);
  game.play(mv("e2a6")).expect("e2a6");
  let (second, _) = ask(&mut session, request("one", &game));
  // It is answered at once. The engine is told to stop, and is told nothing more yet.
  assert_eq!(
    session.cancel(first),
    [
      SessionOutput::Answered {
        request: first,
        asked: about,
        answer: Answer::Cancelled,
      },
      send("stop"),
    ]
  );
  assert_eq!(session.cancel(first), NOTHING);
  // What the engine writes of that search from here on is nobody's.
  assert_eq!(
    session.read(
      "info depth 16 seldepth 26 multipv 1 score cp -218 lowerbound nodes 245147 nps 778244 \
       hashfull 83 time 315 pv d5e6 a6e2"
    ),
    NOTHING
  );
  // The next position goes when the stopped search has ended, and not before.
  assert_eq!(
    session.read("bestmove d5e6 ponder a6e2"),
    [
      format!("position fen {BUSY} moves e2a6").as_str(),
      "go depth 6"
    ]
    .map(send)
  );
  let outputs = session.read("bestmove h3g2 ponder h1g1");
  assert_eq!(answered(&outputs).0, second);
}

#[test]
fn a_request_taken_back_before_the_engine_is_ready_never_reaches_it() {
  let mut session = greeted();
  let game = game(START, "");
  let (first, outputs) = ask(&mut session, request("two", &game));
  assert_eq!(outputs.len(), 9);
  let next = self::game(START, "f1g3");
  let (second, _) = ask(&mut session, request("two", &next));
  // Nothing is being searched, so there is nothing to stop.
  assert_eq!(
    session.cancel(first),
    [SessionOutput::Answered {
      request: first,
      asked: asked("two", &game),
      answer: Answer::Cancelled,
    }]
  );
  // The one behind it is about the same game and set the same, and the engine has been told
  // both. So it goes straight to its position once the engine is ready.
  assert_eq!(
    session.read("readyok"),
    [
      format!("position fen {START} moves f1g3").as_str(),
      "go depth 6"
    ]
    .map(send)
  );
  let outputs = session.read("bestmove h7h5");
  assert_eq!(answered(&outputs).0, second);
}

#[test]
fn a_request_taken_back_before_the_engine_has_said_who_it_is_is_never_sent() {
  let mut session = Session::new();
  let game = game(START, "");
  let (first, outputs) = ask(&mut session, request("one", &game));
  assert_eq!(outputs, [send("uci")]);
  let outputs = session.cancel(first);
  assert_eq!(
    answered(&outputs),
    (first, &asked("one", &game), &Answer::Cancelled)
  );
  assert_eq!(
    session.read("uciok"),
    [SessionOutput::Named {
      name: None,
      author: None,
      options: Vec::new(),
    }]
  );
}

#[test]
fn a_game_that_is_over_is_answered_without_the_engine() {
  let white_mates = Evaluation::Mate {
    winner: Color::White,
    moves: 0,
  };
  for (fen, status, evaluation, stockfish) in [
    (
      MATED,
      Status::Checkmate {
        winner: Color::White,
      },
      white_mates,
      Some(("mated", "info depth 0 score mate 0")),
    ),
    (
      STALEMATED,
      Status::Draw(DrawReason::Stalemate),
      Evaluation::Centipawns(0),
      Some(("stalemated", "info depth 0 score cp 0")),
    ),
    (
      "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
      Status::Draw(DrawReason::InsufficientMaterial),
      Evaluation::Centipawns(0),
      None,
    ),
  ] {
    let game = game(fen, "");
    let mut session = Session::new();
    let (over, outputs) = ask(&mut session, request("over", &game));
    assert_eq!(
      outputs,
      [SessionOutput::Answered {
        request: over,
        asked: asked("over", &game),
        answer: Answer::Over { status, evaluation },
      }],
      "{fen}"
    );
    // The engine was not so much as greeted.
    assert_eq!(session.start(), [send("uci")]);
    // The evaluation is the one Stockfish gave when it was asked all the same, as recorded.
    if let Some((conversation, said)) = stockfish {
      let (_, lines) = conversations()
        .into_iter()
        .find(|(name, _)| name == conversation)
        .expect(conversation);
      assert!(lines.contains(&Line::Sent(format!("position fen {fen}"))));
      assert!(lines.contains(&Line::Wrote(said.to_owned())));
      let told = Analysis::new(game.position(), &info(said), None).expect("no move to refuse");
      assert_eq!(told.evaluation, Some(evaluation));
    }
  }
}

#[test]
fn an_earlier_position_of_a_game_that_is_over_is_still_asked() {
  // Black mates on the fourth ply.
  let game = game(STANDARD, "f2f3 e7e5 g2g4 d8h4");
  let mut session = greeted();
  let (over, outputs) = ask(&mut session, request("fool", &game));
  assert_eq!(
    answered(&outputs),
    (
      over,
      &asked("fool", &game),
      &Answer::Over {
        status: Status::Checkmate {
          winner: Color::Black
        },
        evaluation: Evaluation::Mate {
          winner: Color::Black,
          moves: 0
        },
      }
    )
  );
  // The position before the mate is one the engine can be asked about.
  let (before, outputs) = ask(
    &mut session,
    Request {
      ply: Some(3),
      ..request("fool", &game)
    },
  );
  assert_eq!(outputs.len(), 9);
  assert_eq!(
    session.read("readyok"),
    [
      "position fen rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1 moves f2f3 e7e5 g2g4",
      "go depth 6",
    ]
    .map(send)
  );
  let outputs = session.read("bestmove d8h4");
  let (of, about, answer) = answered(&outputs);
  assert_eq!(of, before);
  assert_eq!(
    *about,
    Asked {
      game_id: "fool".to_owned(),
      revision: 4,
      ply: 3,
      position: *game.inspect(3).expect("the third ply").position,
    }
  );
  assert_eq!(
    found(answer).best.as_ref().map(|best| best.san.as_str()),
    Some("Qh4#")
  );
  // The last position is over whether it is asked for by its number or not.
  let (_, outputs) = ask(
    &mut session,
    Request {
      ply: Some(4),
      ..request("fool", &game)
    },
  );
  assert!(matches!(answered(&outputs).2, Answer::Over { .. }));
}

#[test]
fn a_position_the_game_does_not_have_is_no_request() {
  let mut game = game(START, "f1g3");
  let mut session = Session::new();
  let beyond = |game: &Game, session: &mut Session, ply| {
    session
      .ask(Request {
        ply: Some(ply),
        ..request("one", game)
      })
      .is_none()
  };
  assert!(beyond(&game, &mut session, 2));
  // A move that was taken back is out of reach.
  assert!(game.undo());
  assert!(beyond(&game, &mut session, 1));
  // Nothing came of either: the engine has not been greeted.
  assert_eq!(session.start(), [send("uci")]);
}

#[test]
fn an_engine_that_is_gone_fails_every_request_that_waits_and_every_one_after() {
  let game = game(BUSY, "");
  let next = self::game(BUSY, "e2a6");
  let (mut session, first) = searching("one", &game);
  let (second, _) = ask(&mut session, request("one", &next));
  let gone = || Answer::Failed(Failure::Gone("the engine ended".to_owned()));
  // The one being searched, and then the one that waited.
  assert_eq!(
    session.gone("the engine ended"),
    [
      SessionOutput::Answered {
        request: first,
        asked: asked("one", &game),
        answer: gone(),
      },
      SessionOutput::Answered {
        request: second,
        asked: asked("one", &next),
        answer: gone(),
      },
    ]
  );
  // Told again, there is nobody left to fail, and the first reason stands.
  assert_eq!(session.gone("it went silent"), NOTHING);
  let (third, outputs) = ask(&mut session, request("one", &game));
  assert_eq!(
    outputs,
    [SessionOutput::Answered {
      request: third,
      asked: asked("one", &game),
      answer: gone(),
    }]
  );
  // Nothing is sent to an engine that is gone, and nothing it wrote is heard.
  assert_eq!(session.start(), NOTHING);
  assert_eq!(session.read("bestmove d5e6"), NOTHING);
  assert_eq!(session.read("readyok"), NOTHING);
  assert_eq!(session.cancel(first), NOTHING);
  // A game that is over needs no engine, and is answered as ever.
  let over = self::game(MATED, "");
  let (_, outputs) = ask(&mut session, request("over", &over));
  assert!(matches!(answered(&outputs).2, Answer::Over { .. }));
}

#[test]
fn an_engine_gone_before_it_said_who_it_is_fails_what_waited_for_it() {
  let mut session = Session::new();
  let game = game(START, "");
  let (first, _) = ask(&mut session, request("one", &game));
  let outputs = session.gone("it never answered");
  assert_eq!(
    answered(&outputs),
    (
      first,
      &asked("one", &game),
      &Answer::Failed(Failure::Gone("it never answered".to_owned()))
    )
  );
  // What it had said it can be set to was not all of it, and is not kept.
  let mut session = Session::new();
  session.start();
  offer(&mut session);
  session.gone("it never answered");
  assert!(session.offered().is_empty());
  // An engine that was never greeted can be gone too.
  let mut session = Session::new();
  assert_eq!(session.gone("it would not start"), NOTHING);
  assert_eq!(session.start(), NOTHING);
}

#[test]
fn an_engine_gone_while_it_was_being_made_ready_fails_the_request_it_was_for() {
  let mut session = greeted();
  let game = game(START, "");
  let (first, outputs) = ask(&mut session, request("one", &game));
  assert_eq!(sends(&outputs).last(), Some(&"isready"));
  let outputs = session.gone("it went silent");
  assert_eq!(
    answered(&outputs),
    (
      first,
      &asked("one", &game),
      &Answer::Failed(Failure::Gone("it went silent".to_owned()))
    )
  );
}

#[test]
fn a_request_taken_back_is_not_answered_again_when_the_engine_goes() {
  let game = game(BUSY, "");
  let (mut session, first) = searching("one", &game);
  assert_eq!(session.cancel(first).len(), 2);
  assert_eq!(session.gone("the engine ended"), NOTHING);
}

/// A request that fails because the engine cannot be set as it says.
fn unsupported(error: OptionError) -> Answer {
  Answer::Failed(Failure::Unsupported(error))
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
fn a_request_the_engine_cannot_be_set_for_fails_and_the_engine_is_sent_nothing() {
  // Stockfish as recorded: one thread, no tablebases, an Elo of 1320 and up.
  let game = game(START, "f1g3 f8g6");
  let mut session = greeted();
  for (options, error) in [
    (
      EngineOptions {
        threads: 64,
        ..EngineOptions::default()
      },
      out_of_range("Threads", 64, 1, 1),
    ),
    (
      EngineOptions {
        tablebases: Some("/tablebases".to_owned()),
        ..EngineOptions::default()
      },
      not_offered("SyzygyPath"),
    ),
    (
      EngineOptions {
        elo: Some(100),
        ..EngineOptions::default()
      },
      out_of_range("UCI_Elo", 100, 1320, 3190),
    ),
  ] {
    let (refused, outputs) = ask(
      &mut session,
      Request {
        options,
        ..request("one", &game)
      },
    );
    assert_eq!(
      answered(&outputs),
      (refused, &asked("one", &game), &unsupported(error))
    );
  }
  // That is all that came of them. A request the engine can be set for goes as the first
  // request does: nothing was sent before it, so the engine has still to be set.
  let (_, outputs) = ask(&mut session, request("one", &game));
  let mut expected = SET.to_vec();
  expected.extend(["ucinewgame", "isready"]);
  assert_eq!(sends(&outputs), expected);
  assert_eq!(outputs.len(), 9);
}

#[test]
fn a_request_the_engine_cannot_be_set_for_fails_when_its_turn_comes() {
  let game = game(START, "f1g3 f8g6");
  let next = self::game(START, "f1g3 f8g6 d2d4");
  let (mut session, first) = searching("one", &game);
  let (second, outputs) = ask(
    &mut session,
    Request {
      options: EngineOptions {
        threads: 4,
        ..EngineOptions::default()
      },
      ..request("one", &game)
    },
  );
  assert_eq!(outputs, NOTHING);
  let (third, _) = ask(&mut session, request("one", &next));
  // The search ends: its answer, then the refusal, then the request behind it goes.
  let outputs = session.read("bestmove d2d4 ponder e7e6");
  assert_eq!(answered(&outputs[..1]).0, first);
  assert_eq!(
    answered(&outputs[1..2]),
    (
      second,
      &asked("one", &game),
      &unsupported(out_of_range("Threads", 4, 1, 1))
    )
  );
  assert_eq!(
    sends(&outputs[2..]),
    [
      format!("position fen {START} moves f1g3 f8g6 d2d4").as_str(),
      "go depth 6"
    ]
  );
  let outputs = session.read("bestmove h7h5");
  assert_eq!(answered(&outputs).0, third);
}

#[test]
fn an_engine_that_does_not_play_chess960_is_asked_nothing() {
  let game = game(START, "f1g3 f8g6");
  let mut session = Session::new();
  let (first, outputs) = ask(&mut session, request("one", &game));
  assert_eq!(outputs, [send("uci")]);
  let (second, _) = ask(&mut session, request("one", &game));
  // Everything Stockfish offers but that.
  let without: Vec<&str> = OFFERED
    .into_iter()
    .filter(|line| !line.contains("UCI_Chess960"))
    .collect();
  for line in &without {
    session.read(line);
  }
  let refused = || unsupported(not_offered("UCI_Chess960"));
  // It is told who the engine is all the same, and then every request that waited fails.
  let outputs = session.read("uciok");
  assert!(
    matches!(&outputs[0], SessionOutput::Named { options, .. } if options.len() == 12),
    "{outputs:?}"
  );
  assert_eq!(
    outputs[1..],
    [
      SessionOutput::Answered {
        request: first,
        asked: asked("one", &game),
        answer: refused(),
      },
      SessionOutput::Answered {
        request: second,
        asked: asked("one", &game),
        answer: refused(),
      },
    ]
  );
  // And so does every one after. The engine was greeted, and sent nothing else.
  let (third, outputs) = ask(&mut session, request("one", &game));
  assert_eq!(
    answered(&outputs),
    (third, &asked("one", &game), &refused())
  );
}

#[test]
fn a_best_move_that_makes_no_sense_fails_its_request_and_no_other() {
  let game = game(START, "f1g3 f8g6");
  let next = self::game(START, "f1g3 f8g6 d2d4");
  let no_move = |text: &str| Failure::NotAMove(text.parse::<Move>().expect_err(text));
  for (said, failure) in [
    // Text that is no move, and no text at all.
    ("bestmove e9e4", no_move("e9e4")),
    ("bestmove", no_move("")),
    // A move, and Black's: White is to move.
    ("bestmove e7e5", Failure::Illegal(mv("e7e5"))),
    // No move, of a position that has twenty.
    ("bestmove (none)", Failure::NoMove),
    ("bestmove 0000", Failure::NoMove),
  ] {
    let (mut session, first) = searching("one", &game);
    let (second, _) = ask(&mut session, request("one", &next));
    session.read("info depth 6 seldepth 7 multipv 1 score cp 61 nodes 1562 pv d2d4 e7e6");
    let outputs = session.read(said);
    assert_eq!(
      answered(&outputs[..1]),
      (first, &asked("one", &game), &Answer::Failed(failure)),
      "{said}"
    );
    // The search has ended all the same, and the next request goes and is answered.
    assert_eq!(
      sends(&outputs[1..]),
      [
        format!("position fen {START} moves f1g3 f8g6 d2d4").as_str(),
        "go depth 6"
      ],
      "{said}"
    );
    let outputs = session.read("bestmove h7h5 ponder h2h4");
    let (of, _, answer) = answered(&outputs);
    assert_eq!(of, second);
    assert_eq!(
      found(answer).best.as_ref().map(|best| best.mv),
      Some(mv("h7h5"))
    );
  }
}

#[test]
fn what_the_engine_writes_when_nothing_waits_for_it_is_passed_over() {
  let strays = [
    "uciok",
    "readyok",
    "bestmove d2d4",
    "info depth 1 score cp 1 pv d2d4",
    "id name Another",
    "option name Stray type check default true",
    "",
    "anything at all",
  ];
  // Before the engine is greeted.
  let mut session = Session::new();
  for line in strays {
    assert_eq!(session.read(line), NOTHING, "{line:?}");
  }
  // A `uciok` from before the greeting is no answer to it, and neither is a name or an
  // option.
  let game = game(START, "f1g3 f8g6");
  let (first, outputs) = ask(&mut session, request("one", &game));
  assert_eq!(outputs, [send("uci")]);
  // Until it says who it is, that it is ready or has a move means nothing.
  assert_eq!(session.read("readyok"), NOTHING);
  assert_eq!(session.read("bestmove d2d4"), NOTHING);
  offer(&mut session);
  let outputs = session.read("uciok");
  assert_eq!(
    outputs.first(),
    Some(&SessionOutput::Named {
      name: None,
      author: None,
      options: offered(),
    })
  );
  assert_eq!(outputs.len(), 10);
  // Until it is ready, a move and a line are nobody's.
  assert_eq!(session.read("bestmove d2d4"), NOTHING);
  assert_eq!(session.read("info depth 1 score cp 1 pv d2d4"), NOTHING);
  assert_eq!(session.read("uciok"), NOTHING);
  assert_eq!(sends(&session.read("readyok")).len(), 2);
  // While it searches, only its lines and its move are heard.
  assert_eq!(session.read("readyok"), NOTHING);
  assert_eq!(session.read("uciok"), NOTHING);
  assert_eq!(session.read("anything at all"), NOTHING);
  let outputs = session.read("bestmove d2d4");
  assert_eq!(answered(&outputs).0, first);
  // And with nothing asked, nothing is.
  for line in strays {
    assert_eq!(session.read(line), NOTHING, "{line:?}");
  }
}

#[test]
fn an_answer_says_what_it_was_asked_about_as_it_was_when_it_was_asked() {
  let mut game = game(START, "f1g3 f8g6 d2d4");
  assert!(game.undo());
  assert!(game.redo());
  let mut session = greeted();
  let (first, _) = ask(
    &mut session,
    Request {
      ply: Some(1),
      ..request("one", &game)
    },
  );
  // Three moves, one taken back and put back: five changes. And the position after the
  // first move, worked out from the start.
  let about = Asked {
    game_id: "one".to_owned(),
    revision: 5,
    ply: 1,
    position: read(START).play(mv("f1g3")).expect("f1g3"),
  };
  // The game goes on before the engine answers. The answer is still about what was asked.
  game.play(mv("h7h5")).expect("h7h5");
  assert_eq!(
    sends(&session.read("readyok")),
    [
      format!("position fen {START} moves f1g3").as_str(),
      "go depth 6"
    ]
  );
  let outputs = session.read(
    "info depth 8 seldepth 9 multipv 1 score cp -20 wdl 8 952 40 nodes 5385 nps 538500 hashfull 0 \
     time 10 pv h7h5 h2h4 c7c5 c2c4 b8c6 e2e3 e7e6 g3h5",
  );
  assert!(
    matches!(outputs.as_slice(), [SessionOutput::Progress { request, asked, .. }]
      if *request == first && *asked == about),
    "{outputs:?}"
  );
  let outputs = session.read("bestmove h7h5 ponder h2h4");
  let (of, asked, answer) = answered(&outputs);
  assert_eq!((of, asked), (first, &about));
  assert_eq!(found(answer).evaluation, Some(Evaluation::Centipawns(20)));
}

/// One `ask` of a recorded conversation, and what the test works out for itself about it
/// from the words of the recording.
struct Asking {
  /// The request, as the recording's line has it.
  ask: ScriptedAsk,
  /// What an answer to it has to say it was asked about.
  about: Asked,
  /// The line that tells an engine its position.
  told: String,
  /// The request the session made of it.
  request: RequestId,
}

impl Asking {
  fn read(fields: &BTreeMap<&str, &str>) -> Asking {
    let ask = ScriptedAsk::read(fields);
    let fen = fields["fen"];
    let moves: Vec<&str> = fields
      .get("moves")
      .map(|moves| moves.split_whitespace().collect())
      .unwrap_or_default();
    // The moves that lead to the position asked about, and the line that says so.
    let led = &moves[..ask.ply.unwrap_or(moves.len())];
    let told = if led.is_empty() {
      format!("position fen {fen}")
    } else {
      format!("position fen {fen} moves {}", led.join(" "))
    };
    let position = led.iter().fold(read(fen), |position, text| {
      position.play(mv(text)).expect(text)
    });
    Asking {
      about: Asked {
        game_id: fields["game"].to_owned(),
        // Every move played is one change, and nothing else was done to these games.
        revision: u32::try_from(moves.len()).expect("a short game"),
        ply: led.len(),
        position,
      },
      ask,
      told,
      request: RequestId::from(0),
    }
  }

  /// The answer to it.
  fn answered(&self, answer: Answer) -> SessionOutput {
    SessionOutput::Answered {
      request: self.request,
      asked: self.about.clone(),
      answer,
    }
  }
}

/// Why the Stockfish of the recordings cannot be set to these, if it cannot. Worked out
/// here by hand from what its `option` lines say: one thread and no more, an Elo from 1320
/// to 3190, and no tablebases.
fn refused(options: &EngineOptions) -> Option<OptionError> {
  let elo = options.elo.filter(|elo| !(1320..=3190).contains(elo));
  if options.threads != 1 {
    Some(out_of_range("Threads", i64::from(options.threads), 1, 1))
  } else if let Some(elo) = elo {
    Some(out_of_range("UCI_Elo", i64::from(elo), 1320, 3190))
  } else {
    options
      .tablebases
      .as_ref()
      .map(|_| not_offered("SyzygyPath"))
  }
}

/// The line a search is answered from, found in its text and not by the reader: the last
/// that is the engine's best and is no bound.
fn last_exact<'a>(lines: &[&'a str]) -> &'a str {
  lines
    .iter()
    .rev()
    .find(|line| line.contains(" multipv 1 ") && !line.contains("bound"))
    .expect("a line that is exact")
}

/// What a session answered with, apart from lines to send. It has to come before them.
fn events(outputs: Vec<SessionOutput>, pending: &mut VecDeque<String>) -> Vec<SessionOutput> {
  let mut events = Vec::new();
  for output in outputs {
    match output {
      SessionOutput::Send(line) => pending.push_back(line),
      event => {
        assert!(pending.is_empty(), "{event:?} came after a line to send");
        events.push(event);
      }
    }
  }
  events
}

/// Puts a recorded conversation to a session: does what the caller did where it did it,
/// hands over each line the engine wrote, and holds the session to sending what was sent,
/// to the letter and at that moment. Every event is checked against what the recording
/// says for itself. Gives the answers in the order they came: which `ask`, from 1, and what.
fn replay(name: &str, lines: &[Line]) -> Vec<(usize, Answer)> {
  let mut session = Session::new();
  // What the session has said to send that the recording has not come to yet.
  let mut pending = VecDeque::new();
  let mut asks: Vec<Asking> = Vec::new();
  let mut answers: Vec<(usize, Answer)> = Vec::new();
  // Which `ask` the engine is searching for, and the scored lines of that search so far.
  let mut searched: Option<usize> = None;
  let mut search: Vec<&str> = Vec::new();
  for (at, line) in lines.iter().enumerate() {
    let done = |index: usize, answers: &[(usize, Answer)]| {
      answers.iter().any(|(number, _)| *number == index + 1)
    };
    let (outputs, expected) = match line {
      Line::Sent(text) => {
        assert_eq!(
          pending.pop_front().as_deref(),
          Some(text.as_str()),
          "{name}, line {at}"
        );
        if text.starts_with("position ") {
          // The first request still waiting whose position this is.
          searched = asks
            .iter()
            .enumerate()
            .position(|(index, asking)| asking.told == *text && !done(index, &answers));
          assert!(searched.is_some(), "{name}: nobody asked for {text}");
          search.clear();
        }
        continue;
      }
      Line::Did(did) => {
        assert!(pending.is_empty(), "{name}, line {at}: {pending:?}");
        let (verb, fields) = fields(did);
        match verb {
          "start" => (session.start(), Vec::new()),
          "ask" => {
            let mut asking = Asking::read(&fields);
            let (request, outputs) = session.ask(asking.ask.request()).expect(did);
            asking.request = request;
            // A game that is over is answered there and then, by what has come of it.
            let over = match asking.ask.game.status() {
              _ if asking.about.ply != asking.ask.game.ply() => None,
              Status::Ongoing => None,
              status @ Status::Checkmate { winner } => Some(Answer::Over {
                status,
                evaluation: Evaluation::Mate { winner, moves: 0 },
              }),
              status @ Status::Draw(_) => Some(Answer::Over {
                status,
                evaluation: Evaluation::Centipawns(0),
              }),
            };
            // So is one the engine cannot be set for. The recordings ask for such a thing
            // only while the engine does nothing else, so its turn is at once.
            let decided = over.or_else(|| refused(&asking.ask.options).map(unsupported));
            let expected = decided
              .map(|answer| {
                answers.push((asks.len() + 1, answer.clone()));
                asking.answered(answer)
              })
              .into_iter()
              .collect();
            asks.push(asking);
            (outputs, expected)
          }
          "cancel" => {
            let number: usize = fields["ask"].parse().expect("which ask");
            let asking = &asks[number - 1];
            answers.push((number, Answer::Cancelled));
            (
              session.cancel(asking.request),
              vec![asking.answered(Answer::Cancelled)],
            )
          }
          "gone" => {
            let failed = Answer::Failed(Failure::Gone(fields["reason"].to_owned()));
            let waiting: Vec<usize> = (0..asks.len())
              .filter(|index| !done(*index, &answers))
              .collect();
            let expected = waiting
              .into_iter()
              .map(|index| {
                answers.push((index + 1, failed.clone()));
                asks[index].answered(failed.clone())
              })
              .collect();
            (session.gone(fields["reason"]), expected)
          }
          other => panic!("{name}: a caller does not {other}"),
        }
      }
      Line::Wrote(text) => {
        assert!(pending.is_empty(), "{name}, line {at}: {pending:?}");
        let outputs = session.read(text);
        let heard = searched.filter(|index| !done(*index, &answers));
        let expected = match (text.split_whitespace().next(), heard) {
          (Some("uciok"), _) => vec![SessionOutput::Named {
            name: Some(NAME.to_owned()),
            author: Some(AUTHOR.to_owned()),
            options: offered(),
          }],
          // A line with a score, of a search somebody still waits for.
          (Some("info"), Some(index)) if text.contains(" score ") => {
            search.push(text);
            let asking = &asks[index];
            let rank = text
              .split_once(" multipv ")
              .and_then(|(_, rest)| rest.split_whitespace().next())
              .map_or(1, |rank| rank.parse().expect("a rank"));
            vec![SessionOutput::Progress {
              request: asking.request,
              asked: asking.about.clone(),
              rank,
              analysis: Analysis::new(&asking.about.position, &info(text), None)
                .expect("no move to refuse"),
            }]
          }
          (Some("bestmove"), Some(index)) => {
            let asking = &asks[index];
            let best = text.split_whitespace().nth(1).map(mv);
            let analysis = Analysis::new(&asking.about.position, &info(last_exact(&search)), best)
              .expect("a legal move");
            let answer = Answer::Found {
              engine: Some(NAME.to_owned()),
              analysis,
            };
            answers.push((index + 1, answer.clone()));
            vec![asking.answered(answer)]
          }
          _ => Vec::new(),
        };
        if text.starts_with("bestmove") {
          searched = None;
        }
        (outputs, expected)
      }
    };
    assert_eq!(
      events(outputs, &mut pending),
      expected,
      "{name}, line {at}: {line:?}"
    );
  }
  assert!(pending.is_empty(), "{name}: {pending:?} was never sent");
  // Every request was answered, and once.
  let mut numbers: Vec<usize> = answers.iter().map(|(number, _)| *number).collect();
  numbers.sort_unstable();
  assert_eq!(numbers, (1..=asks.len()).collect::<Vec<usize>>(), "{name}");
  answers
}

/// A recorded conversation with a session, by its name.
fn conversation(name: &str) -> Vec<Line> {
  conversations()
    .into_iter()
    .find(|(recorded, _)| recorded == name)
    .unwrap_or_else(|| panic!("no conversation is named {name}"))
    .1
}

/// Which request each answer was to and what kind of answer it was, in the order they came.
fn kinds(answers: &[(usize, Answer)]) -> Vec<(usize, &'static str)> {
  answers
    .iter()
    .map(|(number, answer)| {
      let kind = match answer {
        Answer::Found { .. } => "found",
        Answer::Over { .. } => "over",
        Answer::Cancelled => "cancelled",
        Answer::Failed(_) => "failed",
      };
      (*number, kind)
    })
    .collect()
}

#[test]
fn a_session_tells_stockfish_what_it_was_told_in_the_recording_and_hears_what_it_answered() {
  let answers = replay("a-session", &conversation("a-session"));
  assert_eq!(
    kinds(&answers),
    [
      (1, "found"),
      (2, "found"),
      (3, "found"),
      (4, "found"),
      (5, "over")
    ]
  );
  // What was found, read off the recording by hand.
  let told = |index: usize| {
    let analysis = found(&answers[index].1);
    (
      analysis.best.as_ref().map(|best| best.san.as_str()),
      analysis.evaluation,
      analysis.depth,
      analysis.bound,
    )
  };
  let cp = |cp| Some(Evaluation::Centipawns(cp));
  // White to move: `score cp 61`, and `bestmove d2d4`.
  assert_eq!(told(0), (Some("d4"), cp(61), Some(6), ScoreBound::Exact));
  // Black to move: `score cp -47` is 47 for White.
  assert_eq!(told(1), (Some("h5"), cp(47), Some(6), ScoreBound::Exact));
  // The search to 5000 nodes ended on `depth 7 … score cp -22 upperbound`. Its last exact
  // line was `depth 6 … score cp -22`, for Black.
  assert_eq!(told(2), (Some("h5"), cp(22), Some(6), ScoreBound::Exact));
  // Three lines were asked for, and the last one written was the third. The answer is the
  // first: mate in one.
  assert_eq!(
    told(3),
    (
      Some("Ra8#"),
      Some(Evaluation::Mate {
        winner: Color::White,
        moves: 1
      }),
      Some(5),
      ScoreBound::Exact
    )
  );
  assert_eq!(
    answers[4].1,
    Answer::Over {
      status: Status::Checkmate {
        winner: Color::White
      },
      evaluation: Evaluation::Mate {
        winner: Color::White,
        moves: 0
      },
    }
  );
}

#[test]
fn a_session_takes_requests_back_as_stockfish_was_told_in_the_recording() {
  let name = "a-session-with-requests-taken-back";
  let answers = replay(name, &conversation(name));
  // The first while it was searched, the third before the engine was ready, the sixth
  // while it waited its turn. Each was answered when it was taken back.
  assert_eq!(
    kinds(&answers),
    [
      (1, "cancelled"),
      (2, "found"),
      (3, "cancelled"),
      (4, "found"),
      (6, "cancelled"),
      (5, "found")
    ]
  );
  // The search for 600 milliseconds ended on `depth 19 … score cp 32 upperbound`, and is
  // answered from the line before it: `depth 18 … score cp 38`, with White to move.
  let last = found(&answers[5].1);
  assert_eq!(
    (last.depth, last.evaluation, last.bound),
    (
      Some(18),
      Some(Evaluation::Centipawns(38)),
      ScoreBound::Exact
    )
  );
  assert_eq!(last.best.as_ref().map(|best| best.san.as_str()), Some("h4"));
}

#[test]
fn a_session_whose_engine_ends_fails_what_waited_as_recorded() {
  let name = "a-session-whose-engine-ends";
  let answers = replay(name, &conversation(name));
  let failed = Answer::Failed(Failure::Gone("the engine ended".to_owned()));
  assert_eq!(answers, [(1, failed.clone()), (2, failed)]);
}

#[test]
fn a_session_searches_to_several_limits_as_stockfish_was_told_in_the_recording() {
  let name = "a-session-with-several-limits";
  let answers = replay(name, &conversation(name));
  assert_eq!(
    kinds(&answers),
    [(1, "found"), (2, "found"), (3, "found"), (4, "found")]
  );
  // How deep each search got, read off the recording by hand. It is the depth of the last
  // line that was exact, which is how a caller tells a search that reached its depth from
  // one that was cut short.
  let reached = |index: usize| {
    let analysis = found(&answers[index].1);
    (analysis.depth, analysis.evaluation)
  };
  let cp = |cp| Some(Evaluation::Centipawns(cp));
  // `go depth 6 movetime 10000`: the depth came first.
  assert_eq!(reached(0), (Some(6), cp(61)));
  // `go depth 40 movetime 300`: the time did, on `depth 17 … upperbound`.
  assert_eq!(reached(1), (Some(16), cp(19)));
  // `go depth 40 nodes 20000`: the nodes did, on `depth 11 … lowerbound`.
  assert_eq!(reached(2), (Some(10), cp(27)));
  // `go depth 12 nodes 2000000 movetime 10000`: the depth again.
  assert_eq!(reached(3), (Some(12), cp(32)));
}

#[test]
fn a_session_refuses_what_stockfish_cannot_be_set_to_and_sends_it_nothing() {
  let name = "a-session-with-options-the-engine-does-not-take";
  let answers = replay(name, &conversation(name));
  assert_eq!(
    answers[..3],
    [
      (1, unsupported(out_of_range("Threads", 64, 1, 1))),
      (2, unsupported(not_offered("SyzygyPath"))),
      (3, unsupported(out_of_range("UCI_Elo", 100, 1320, 3190))),
    ]
  );
  // Held to an Elo it takes, it searched and played `e2e3`, which is not the move its
  // line began with.
  let last = found(&answers[3].1);
  assert_eq!(last.best.as_ref().map(|best| best.san.as_str()), Some("e3"));
  assert_eq!(sans(&last.line), ["h4", "h5", "d4", "e6"]);
  assert_eq!(answers.len(), 4);
}

#[test]
fn asked_everything_at_once_a_session_tells_the_engine_the_same() {
  let lines = conversation("a-session");
  let recorded: Vec<&str> = lines
    .iter()
    .filter_map(|line| match line {
      Line::Sent(text) => Some(text.as_str()),
      _ => None,
    })
    .collect();
  // Everything the caller did, before the engine has written a word. Then what it wrote.
  let mut session = Session::new();
  let mut sent = Vec::new();
  let mut answered = 0;
  let mut hear = |outputs: Vec<SessionOutput>| {
    for output in outputs {
      match output {
        SessionOutput::Send(line) => sent.push(line),
        SessionOutput::Answered { .. } => answered += 1,
        _ => {}
      }
    }
  };
  for line in &lines {
    if let Line::Did(did) = line {
      match fields(did) {
        ("start", _) => hear(session.start()),
        ("ask", fields) => hear(
          session
            .ask(ScriptedAsk::read(&fields).request())
            .expect(did)
            .1,
        ),
        (other, _) => panic!("a caller does not {other} here"),
      }
    }
  }
  for line in &lines {
    if let Line::Wrote(text) = line {
      hear(session.read(text));
    }
  }
  assert_eq!(sent, recorded);
  assert_eq!(answered, 5);
}

/// What a caller or an engine does next, for the property below.
#[derive(Debug, Clone)]
enum Step {
  Start,
  Ask {
    game: usize,
    game_id: usize,
    ply: Option<usize>,
    limit: usize,
    options: usize,
    fresh: bool,
  },
  Cancel(u32),
  Wrote(String),
  /// The engine says what it can be set to: one of three engines' worth of options.
  Offers(usize),
  Gone,
}

/// What one of three engines says it can be set to: Stockfish as recorded, the same with no
/// Chess960, and a build with eight threads that reads tablebases.
fn offers(engine: usize) -> Vec<String> {
  let stockfish = OFFERED.iter().map(|line| (*line).to_owned());
  match engine {
    0 => stockfish.collect(),
    1 => stockfish
      .filter(|line| !line.contains("UCI_Chess960"))
      .collect(),
    _ => stockfish
      .map(|line| {
        line.replace(
          "Threads type spin default 1 min 1 max 1",
          "Threads type spin default 1 min 1 max 8",
        )
      })
      .chain(["option name SyzygyPath type string default <empty>".to_owned()])
      .collect(),
  }
}

fn step() -> impl Strategy<Value = Step> {
  // What an engine writes: mostly what a session waits for, and now and then anything.
  let wrote = prop_oneof![
    4 => Just("uciok".to_owned()),
    6 => Just("readyok".to_owned()),
    2 => Just("id name An Engine".to_owned()),
    3 => Just("info depth 3 seldepth 4 multipv 1 score cp 13 nodes 90 pv e2e4 e7e5".to_owned()),
    2 => Just("info depth 4 multipv 1 score cp -8 upperbound nodes 190 pv e7e5".to_owned()),
    2 => Just("info depth 4 multipv 2 score mate -2 nodes 190 pv a1a8 zzzz".to_owned()),
    1 => Just("info depth 5 currmove e2e4 currmovenumber 1".to_owned()),
    4 => Just("bestmove e2e4 ponder e7e5".to_owned()),
    3 => Just("bestmove e7e5".to_owned()),
    2 => Just("bestmove a1a8".to_owned()),
    1 => Just("bestmove (none)".to_owned()),
    1 => Just("bestmove nonsense".to_owned()),
    2 => "\\PC{0,24}",
  ];
  prop_oneof![
    1 => Just(Step::Start),
    6 => (0..6_usize, 0..3_usize, proptest::option::of(0..4_usize), 0..3_usize, 0..5_usize, any::<bool>())
      .prop_map(|(game, game_id, ply, limit, options, fresh)| Step::Ask {
        game,
        game_id,
        ply,
        limit,
        options,
        fresh,
      }),
    2 => (0..12_u32).prop_map(Step::Cancel),
    14 => wrote.prop_map(Step::Wrote),
    1 => (0..3_usize).prop_map(Step::Offers),
    1 => Just(Step::Gone),
  ]
}

/// A conversation: most often with an engine that is greeted and says what it can be set
/// to before anything else happens, and now and then with one of which nothing is known.
fn steps() -> impl Strategy<Value = Vec<Step>> {
  let greeting = proptest::option::weighted(0.85, 0..3_usize);
  (greeting, proptest::collection::vec(step(), 0..60)).prop_map(|(greeting, steps)| {
    let greeting = greeting.map(|engine| {
      [
        Step::Start,
        Step::Offers(engine),
        Step::Wrote("uciok".to_owned()),
      ]
    });
    greeting
      .into_iter()
      .flatten()
      .chain(steps)
      // An engine says what it can be set to a line at a time.
      .flat_map(|step| match step {
        Step::Offers(engine) => offers(engine).into_iter().map(Step::Wrote).collect(),
        other => vec![other],
      })
      .collect()
  })
}

fn first_word(line: &str) -> Option<&str> {
  line.split_whitespace().next()
}

/// What an engine at the other end of a session would know of the conversation, kept by
/// the property from the lines alone.
#[derive(Debug, Default)]
struct Heard {
  /// `uci` has been sent.
  greeted: bool,
  /// And `uciok` has come back since.
  named: bool,
  /// `isready` has been sent, and `readyok` has not come back.
  preparing: bool,
  /// `go` has been sent, and `bestmove` has not come back.
  searching: bool,
  /// `stop` has been sent to that search.
  stopped: bool,
  gone: bool,
}

impl Heard {
  /// A line the session sends: whether an engine may be sent it now.
  fn sent(&mut self, line: &str, before: Option<&str>) -> Result<(), TestCaseError> {
    prop_assert!(!self.gone, "{line:?} was sent to an engine that is gone");
    match line {
      "uci" => {
        prop_assert!(!self.greeted, "the engine was greeted twice");
        self.greeted = true;
      }
      "stop" => {
        prop_assert!(self.searching && !self.stopped, "nothing to stop: {self:?}");
        self.stopped = true;
      }
      _ => {
        prop_assert!(self.named, "{line:?} before the engine said who it is");
        prop_assert!(!self.preparing, "{line:?} before the engine was ready");
        prop_assert!(!self.searching, "{line:?} while the engine searched");
        if line == "isready" {
          self.preparing = true;
        } else if line.starts_with("go ") {
          prop_assert!(
            before.is_some_and(|before| before.starts_with("position ")),
            "a search with no position: {before:?}"
          );
          self.searching = true;
          self.stopped = false;
        } else {
          prop_assert!(
            ["setoption name ", "ucinewgame", "position fen "]
              .iter()
              .any(|known| line.starts_with(known)),
            "{line:?} is no line of the protocol"
          );
        }
      }
    }
    Ok(())
  }

  /// A line the engine writes, before the session hears it.
  fn wrote(&mut self, line: &str) {
    match first_word(line) {
      Some("uciok") if self.greeted => self.named = true,
      Some("readyok") => self.preparing = false,
      Some("bestmove") => self.searching = false,
      _ => {}
    }
  }
}

proptest! {
  #[test]
  fn whatever_is_asked_and_written_in_whatever_order_every_request_is_answered_once_and_as_asked(
    steps in steps()
  ) {
    // Games to ask about: three that go on, one of them with a move taken back, two over.
    let mut undone = game(STANDARD, "e2e4 e7e5");
    undone.undo();
    let games = [
      game(STANDARD, ""),
      game(STANDARD, "e2e4"),
      undone,
      game(MATE_IN_ONE, ""),
      game(MATED, ""),
      game(STANDARD, "f2f3 e7e5 g2g4 d8h4"),
    ];
    let limits = [
      limit(Some(4), None, None),
      limit(None, Some(900), None),
      limit(Some(9), Some(5000), Some(50)),
    ];
    // The last two are more than Stockfish as recorded can be set to.
    let options = [
      EngineOptions::default(),
      EngineOptions { lines: 2, ..EngineOptions::default() },
      EngineOptions { elo: Some(1500), wdl: true, ..EngineOptions::default() },
      EngineOptions { threads: 4, ..EngineOptions::default() },
      EngineOptions { tablebases: Some("/tablebases".to_owned()), ..EngineOptions::default() },
    ];
    let mut session = Session::new();
    let mut heard = Heard::default();
    // What the engine said it can be set to while it was being greeted, kept here as the
    // session has to keep it.
    let mut offered: Vec<OfferedOption> = Vec::new();
    let mut asked: BTreeMap<RequestId, (Asked, usize)> = BTreeMap::new();
    let mut answered: BTreeSet<RequestId> = BTreeSet::new();
    let mut named = 0;
    // The end of every conversation here is the engine going, so that nothing is left
    // waiting for a line that will not come.
    for step in steps.into_iter().chain([Step::Gone]) {
      let outputs = match &step {
        Step::Start => session.start(),
        Step::Ask { game, game_id, ply, limit, options: set, fresh } => {
          let game = &games[*game];
          let game_id = ["one", "two", "three"][*game_id];
          let made = session.ask(Request {
            game_id,
            game,
            ply: *ply,
            limit: limits[*limit],
            options: options[*set].clone(),
            fresh: *fresh,
          });
          // No request is made of a position the game does not have, and one is of any it has.
          let reached = ply.unwrap_or(game.ply());
          prop_assert_eq!(made.is_some(), reached <= game.ply());
          let Some((request, outputs)) = made else { continue };
          let position = *game.inspect(reached).expect("a position the game has").position;
          let about = Asked {
            game_id: game_id.to_owned(),
            revision: game.revision(),
            ply: reached,
            position,
          };
          let before = asked.insert(request, (about, *set));
          prop_assert!(before.is_none(), "{request:?} was given to two requests");
          outputs
        }
        Step::Cancel(request) => session.cancel(RequestId::from(*request)),
        Step::Wrote(line) => {
          if let (true, false, EngineLine::Offered(offer)) = (heard.greeted, heard.named, EngineLine::read(line)) {
            offered.push(offer);
          }
          heard.wrote(line);
          session.read(line)
        }
        Step::Offers(_) => unreachable!("each was made a line the engine wrote"),
        Step::Gone => {
          let outputs = session.gone("the engine ended");
          heard.gone = true;
          // Its last answers are let through, and then nothing may be sent.
          prop_assert!(sends(&outputs).is_empty(), "{outputs:?}");
          outputs
        }
      };
      let mut before = None;
      for output in &outputs {
        match output {
          SessionOutput::Send(line) => {
            heard.sent(line, before)?;
            before = Some(line.as_str());
          }
          SessionOutput::Named { options, .. } => {
            named += 1;
            prop_assert!(matches!(&step, Step::Wrote(line) if first_word(line) == Some("uciok")));
            prop_assert_eq!(options, &offered);
          }
          SessionOutput::Progress { request, asked: about, rank, analysis } => {
            prop_assert_eq!(asked.get(request).map(|(about, _)| about), Some(about));
            prop_assert!(!answered.contains(request), "{request:?} was answered already");
            prop_assert!(matches!(&step, Step::Wrote(line) if first_word(line) == Some("info")));
            prop_assert!(*rank >= 1 && analysis.evaluation.is_some());
          }
          SessionOutput::Answered { request, asked: about, answer } => {
            let Some((expected, set)) = asked.get(request) else {
              return Err(TestCaseError::fail(format!("nobody made {request:?}")));
            };
            prop_assert_eq!(expected, about);
            prop_assert!(answered.insert(*request), "{request:?} was answered twice");
            // Whether the engine can be set as the request said, by what it offered.
            let fit = options[*set].fit(&offered);
            match answer {
              // The move found is one the position asked about allows, and it was found by
              // an engine that could be set as asked.
              Answer::Found { analysis, .. } => {
                let best = analysis.best.as_ref().expect("a move");
                let told = about.position.describe(best.mv);
                prop_assert_eq!(told.as_ref(), Ok(best));
                prop_assert_eq!(fit, Ok(()));
              }
              Answer::Failed(Failure::Unsupported(error)) => {
                prop_assert!(heard.named, "refused before the engine said what it takes");
                prop_assert_eq!(fit, Err(error.clone()));
              }
              Answer::Over { .. } => prop_assert!(!about.position.has_legal_move()),
              Answer::Cancelled => prop_assert!(matches!(&step, Step::Cancel(_))),
              Answer::Failed(Failure::Gone(_)) => prop_assert!(heard.gone),
              Answer::Failed(_) => prop_assert!(matches!(&step, Step::Wrote(_))),
            }
          }
        }
      }
      // A position is never told without a search of it following at once.
      prop_assert!(!before.is_some_and(|last| last.starts_with("position ")));
    }
    prop_assert!(named <= 1);
    let asked: BTreeSet<RequestId> = asked.into_keys().collect();
    prop_assert_eq!(answered, asked);
  }
}
