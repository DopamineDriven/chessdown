use proptest::prelude::*;

use super::*;
use crate::castling::CastlingRights;
use crate::error::PlayError;
use crate::moves::Move;
use crate::piece::Color;
use crate::start::ScharnaglId;

fn read(fen: &str) -> Position {
  fen.parse().expect(fen)
}

fn mv(text: &str) -> Move {
  text.parse().expect(text)
}

/// A game of ordinary chess, from its start.
fn standard() -> Game {
  Game::new(Position::start(ScharnaglId::STANDARD))
}

fn game(fen: &str) -> Game {
  Game::new(read(fen))
}

/// Plays moves written as an engine writes them. The game has to take each one.
fn play_all(game: &mut Game, moves: &str) {
  for text in moves.split_whitespace() {
    if let Err(refused) = game.play(mv(text)) {
      panic!("{text}: {refused}");
    }
  }
}

fn sans(game: &Game) -> Vec<&str> {
  game
    .moves()
    .iter()
    .map(|played| played.san.as_str())
    .collect()
}

#[test]
fn a_new_game_stands_at_its_start() {
  let game = standard();
  let start = Position::start(ScharnaglId::STANDARD);
  assert_eq!(*game.start(), start);
  assert_eq!(*game.position(), start);
  assert_eq!(game.ply(), 0);
  assert_eq!(game.revision(), 0);
  assert!(game.moves().is_empty());
  assert!(!game.can_undo());
  assert!(!game.can_redo());
  assert_eq!(game.status(), Status::Ongoing);
}

#[test]
fn a_game_knows_the_number_of_its_start_when_it_is_one_of_the_960() {
  for number in [0, 518, 959] {
    let id = ScharnaglId::try_from(number).expect("a number from 0 to 959");
    assert_eq!(Game::new(Position::start(id)).start_id(), Some(id));
  }
  // A start read from a FEN is known as well, however its rights to castle are spelled.
  assert_eq!(
    game("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").start_id(),
    Some(ScharnaglId::STANDARD)
  );
  assert_eq!(game("4k3/8/8/8/8/8/8/4K2R w H - 0 1").start_id(), None);
  // The number is the start's, and playing on does not change it.
  let mut game = standard();
  play_all(&mut game, "e2e4 e7e5");
  assert_eq!(game.start_id(), Some(ScharnaglId::STANDARD));
}

#[test]
fn a_move_played_joins_the_record() {
  let mut game = standard();
  let played = game.play(mv("e2e4")).expect("e2e4").clone();
  assert_eq!(played.mv, mv("e2e4"));
  assert_eq!(played.san, "e4");
  assert_eq!(
    played.after,
    read("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1")
  );
  assert_eq!(game.moves(), std::slice::from_ref(&played));
  assert_eq!(*game.position(), played.after);
  assert_eq!(game.ply(), 1);
  assert_eq!(game.revision(), 1);
  assert!(game.can_undo());
  assert!(!game.can_redo());
  // The start is where it was.
  assert_eq!(*game.start(), Position::start(ScharnaglId::STANDARD));
}

#[test]
fn a_move_that_is_not_legal_is_refused_and_changes_nothing() {
  let mut game = standard();
  play_all(&mut game, "e2e4 e7e5");
  let before = game.clone();
  assert_eq!(game.play(mv("e4e5")), Err(PlayError::Illegal(mv("e4e5"))));
  assert_eq!(game, before);
  assert_eq!(game.revision(), 2);
}

#[test]
fn a_move_is_taken_back_and_played_again_one_at_a_time() {
  let mut game = standard();
  play_all(&mut game, "e2e4 e7e5 g1f3");
  let line = game.moves().to_vec();

  assert!(game.undo());
  assert_eq!(game.ply(), 2);
  assert_eq!(game.moves(), &line[..2]);
  assert_eq!(*game.position(), line[1].after);
  assert!(game.can_redo());
  assert_eq!(game.revision(), 4);

  assert!(game.undo());
  assert!(game.undo());
  assert_eq!(game.ply(), 0);
  assert_eq!(*game.position(), *game.start());
  assert!(!game.can_undo());
  assert_eq!(game.revision(), 6);

  // There is nothing left to take back, and saying so changes nothing.
  assert!(!game.undo());
  assert_eq!(game.revision(), 6);

  assert!(game.redo());
  assert!(game.redo());
  assert!(game.redo());
  assert_eq!(game.moves(), line);
  assert_eq!(*game.position(), line[2].after);
  assert!(!game.can_redo());
  assert_eq!(game.revision(), 9);

  assert!(!game.redo());
  assert_eq!(game.revision(), 9);
}

#[test]
fn a_move_played_after_one_is_taken_back_drops_what_was_taken_back() {
  let mut game = standard();
  play_all(&mut game, "e2e4 e7e5 g1f3");
  assert!(game.undo());
  assert!(game.undo());
  play_all(&mut game, "e7e6");
  assert_eq!(sans(&game), ["e4", "e6"]);
  assert_eq!(game.ply(), 2);
  assert!(!game.can_redo());
  assert!(!game.redo());
  assert_eq!(sans(&game), ["e4", "e6"]);
}

/// The four shapes of castle, each with the position Stockfish 19 gives after it.
const CASTLES: [(&str, &str, &str); 4] = [
  (
    "4k3/8/8/8/8/8/8/6KR w H - 0 1",
    "g1h1",
    "4k3/8/8/8/8/8/8/5RK1 b - - 1 1",
  ),
  (
    "4k3/8/8/8/8/8/8/3RK3 w D - 0 1",
    "e1d1",
    "4k3/8/8/8/8/8/8/2KR4 b - - 1 1",
  ),
  (
    "4k3/8/8/8/8/8/8/5KR1 w G - 0 1",
    "f1g1",
    "4k3/8/8/8/8/8/8/5RK1 b - - 1 1",
  ),
  (
    "4k3/8/8/8/8/8/8/4K2R w H - 0 1",
    "e1h1",
    "4k3/8/8/8/8/8/8/5RK1 b - - 1 1",
  ),
];

#[test]
fn taking_a_castle_back_gives_the_right_back() {
  for (fen, castle, after) in CASTLES {
    let mut game = game(fen);
    let start = *game.start();
    play_all(&mut game, castle);
    assert_eq!(*game.position(), read(after), "{fen}");
    assert_eq!(game.position().castling(), CastlingRights::NONE, "{fen}");

    assert!(game.undo());
    assert_eq!(*game.position(), start, "{fen}");
    assert_ne!(game.position().castling(), CastlingRights::NONE, "{fen}");

    assert!(game.redo());
    assert_eq!(*game.position(), read(after), "{fen}");
  }
}

#[test]
fn a_rook_that_goes_home_does_not_bring_the_right_back_and_taking_the_moves_back_does() {
  let mut game = game("4k3/8/8/8/8/8/8/4K2R w H - 0 1");
  play_all(&mut game, "h1h2 e8d8 h2h1 d8e8");
  // The pieces stand where they started, and White may no longer castle.
  assert_eq!(*game.position(), read("4k3/8/8/8/8/8/8/4K2R w - - 4 3"));
  assert_eq!(game.play(mv("e1h1")), Err(PlayError::Illegal(mv("e1h1"))));
  for _ in 0..4 {
    assert!(game.undo());
  }
  play_all(&mut game, "e1h1");
  assert_eq!(*game.position(), read("4k3/8/8/8/8/8/8/5RK1 b - - 1 1"));
}

#[test]
fn any_position_up_to_the_live_one_can_be_looked_at() {
  let mut game = standard();
  play_all(&mut game, "e2e4 e7e5 g1f3");
  let line = game.moves().to_vec();
  let revision = game.revision();

  assert_eq!(
    game.inspect(0),
    Some(View {
      ply: 0,
      position: game.start(),
      last_move: None,
      repetitions: 1,
    })
  );
  assert_eq!(
    game.inspect(2),
    Some(View {
      ply: 2,
      position: &line[1].after,
      last_move: Some(&line[1]),
      repetitions: 1,
    })
  );
  assert_eq!(game.inspect(3), Some(game.live()));
  assert_eq!(game.live().last_move, Some(&line[2]));
  assert_eq!(game.inspect(4), None);
  // Looking changes nothing.
  assert_eq!(game.revision(), revision);
  assert_eq!(game.ply(), 3);

  // A move that was taken back is out of sight until it is played again.
  assert!(game.undo());
  assert_eq!(game.inspect(3), None);
  assert_eq!(game.live().ply, 2);
  assert!(game.redo());
  assert_eq!(game.live().ply, 3);
}

/// Positions in which the side to move is mated, with the side that won. The first is from a
/// game. In the second the mated king still holds a right to castle.
const MATED: [(&str, Color); 3] = [
  (
    "5B2/p6p/5pp1/7k/4Np2/7Q/PP4PP/R4RK1 b - - 2 25",
    Color::White,
  ),
  (
    "1rkb2r1/p1pppp2/8/1pP4p/7P/q2PP1P1/b1PB4/R1KB2R1 w Ggb - 5 21",
    Color::Black,
  ),
  ("R5k1/5ppp/8/8/8/8/8/4K3 b - - 1 1", Color::White),
];

#[test]
fn a_side_in_check_with_no_move_has_lost() {
  for (fen, winner) in MATED {
    assert_eq!(game(fen).status(), Status::Checkmate { winner }, "{fen}");
  }
  // The shortest game there is.
  let mut game = standard();
  play_all(&mut game, "f2f3 e7e5 g2g4");
  assert_eq!(game.status(), Status::Ongoing);
  play_all(&mut game, "d8h4");
  assert_eq!(sans(&game), ["f3", "e5", "g4", "Qh4#"]);
  assert_eq!(
    game.status(),
    Status::Checkmate {
      winner: Color::Black
    }
  );
}

/// Positions in which Stockfish 19 finds the side to move in no check and with no move.
const STALEMATED: [&str; 3] = [
  "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1",
  "8/8/8/8/8/5k2/5p2/5K2 w - - 0 1",
  // Here nobody could have mated either. The stalemate is what is said.
  "k7/8/1K6/4B3/8/8/8/8 b - - 0 1",
];

#[test]
fn a_side_with_no_move_and_not_in_check_has_drawn() {
  for fen in STALEMATED {
    assert_eq!(
      game(fen).status(),
      Status::Draw(DrawReason::Stalemate),
      "{fen}"
    );
  }
  let mut game = game("7k/8/6K1/8/8/8/8/5Q2 w - - 0 1");
  play_all(&mut game, "f1f7");
  assert_eq!(game.status(), Status::Draw(DrawReason::Stalemate));
}

#[test]
fn a_game_nobody_can_win_is_drawn() {
  assert_eq!(
    game("8/8/4k3/8/8/4KB2/8/8 w - - 0 1").status(),
    Status::Draw(DrawReason::InsufficientMaterial)
  );
  // The king takes the last pawn, which leaves the two kings.
  let mut game = game("8/8/8/8/2k5/4p3/4K3/8 w - - 0 1");
  assert_eq!(game.status(), Status::Ongoing);
  play_all(&mut game, "e2e3");
  assert_eq!(
    game.status(),
    Status::Draw(DrawReason::InsufficientMaterial)
  );
}

/// The knights go out and come home, which brings the position before them back.
const SHUFFLE: &str = "g1f3 g8f6 f3g1 f6g8 ";

#[test]
fn the_fifth_time_a_position_stands_ends_the_game() {
  let mut game = standard();
  play_all(&mut game, &SHUFFLE.repeat(4));
  // The start has now stood five times: before any move, and after each round of four.
  for (ply, times) in [(0, 1), (4, 2), (8, 3), (12, 4), (16, 5)] {
    let view = game.inspect(ply).expect("a ply that was played");
    assert_eq!(view.repetitions, times, "ply {ply}");
  }
  assert_eq!(game.status(), Status::Draw(DrawReason::FivefoldRepetition));

  // One ply earlier a position stood for the fourth time, and that ends nothing.
  assert!(game.undo());
  assert_eq!(game.live().repetitions, 4);
  assert_eq!(game.status(), Status::Ongoing);
}

/// Games in which positions come again: the start, the moves, and the first ply after which
/// `chess.js` 1.4.0 says a position has stood three times. It says so after every later ply as
/// well.
///
/// In the second the rooks go out and come home first, which costs a right each, so the start
/// is not among the positions that repeat. In the third the pawn that has just moved two can be
/// taken in passing, and so the position after it is not the one the knights come back to. In
/// the fourth nothing can take it, and it is.
const REPEATED: [(&str, &str, &str, usize, usize); 4] = [
  (
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "",
    "g1f3 g8f6 f3g1 f6g8 ",
    4,
    8,
  ),
  (
    "rn2k2r/8/8/8/8/8/8/RN2K2R w KQkq - 0 1",
    "h1g1 h8g8 g1h1 g8h8 ",
    "b1c3 b8c6 c3b1 c6b8 ",
    3,
    12,
  ),
  (
    "4k1n1/8/8/8/3p4/8/4P3/4K1N1 w - - 0 1",
    "e2e4 ",
    "g8f6 g1f3 f6g8 f3g1 ",
    4,
    10,
  ),
  (
    "4k1n1/8/8/8/8/8/4P3/4K1N1 w - - 0 1",
    "e2e4 ",
    "g8f6 g1f3 f6g8 f3g1 ",
    4,
    9,
  ),
];

#[test]
fn a_position_is_counted_as_come_again_when_chess_js_counts_it() {
  for (fen, opening, round, rounds, third) in REPEATED {
    let mut game = game(fen);
    play_all(&mut game, opening);
    play_all(&mut game, &round.repeat(rounds));
    for ply in 0..=game.ply() {
      let view = game.inspect(ply).expect("a ply that was played");
      assert_eq!(view.repetitions >= 3, ply >= third, "{fen} at ply {ply}");
    }
  }
}

#[test]
fn seventy_five_moves_each_without_a_capture_or_a_pawn_move_end_the_game() {
  let mut game = game("4k3/8/8/8/8/8/8/R3K3 w - - 148 100");
  play_all(&mut game, "a1a2");
  assert_eq!(game.position().halfmove_clock(), 149);
  assert_eq!(game.status(), Status::Ongoing);
  play_all(&mut game, "e8d8");
  assert_eq!(game.position().halfmove_clock(), 150);
  assert_eq!(game.status(), Status::Draw(DrawReason::SeventyFiveMoves));
}

#[test]
fn a_pawn_move_starts_the_count_again() {
  let mut game = game("4k3/8/8/8/8/8/4P3/R3K3 w - - 149 100");
  play_all(&mut game, "e2e4");
  assert_eq!(game.position().halfmove_clock(), 0);
  assert_eq!(game.status(), Status::Ongoing);
}

#[test]
fn a_mate_on_the_move_that_fills_the_count_is_a_mate() {
  let mut game = game("6k1/5ppp/8/8/8/8/8/R3K3 w - - 149 100");
  play_all(&mut game, "a1a8");
  assert_eq!(game.position().halfmove_clock(), 150);
  assert_eq!(
    game.status(),
    Status::Checkmate {
      winner: Color::White
    }
  );
}

#[test]
fn a_stalemate_on_the_move_that_fills_the_count_is_a_stalemate() {
  let mut game = game("7k/8/6K1/8/8/8/8/5Q2 w - - 149 80");
  play_all(&mut game, "f1f7");
  assert_eq!(game.position().halfmove_clock(), 150);
  assert_eq!(game.status(), Status::Draw(DrawReason::Stalemate));
}

#[test]
fn once_the_game_has_ended_no_move_is_taken() {
  // A game that starts where it has ended: mated, and drawn with moves still on the board.
  for (fen, text) in [
    ("R5k1/5ppp/8/8/8/8/8/4K3 b - - 1 1", "g8h8"),
    ("8/8/4k3/8/8/4KB2/8/8 w - - 0 1", "e3e4"),
    ("3k4/8/8/8/8/8/R7/4K3 w - - 150 101", "a2a3"),
  ] {
    let mut game = game(fen);
    let before = game.clone();
    assert_eq!(game.play(mv(text)), Err(PlayError::GameOver), "{fen}");
    assert_eq!(game, before, "{fen}");
  }

  // A game played to its end. The move refused is one the position would allow.
  let mut game = standard();
  play_all(&mut game, &SHUFFLE.repeat(4));
  let ended = game.clone();
  assert_eq!(game.play(mv("e2e4")), Err(PlayError::GameOver));
  assert_eq!(game, ended);
}

#[test]
fn the_move_that_ended_the_game_can_be_taken_back_and_the_game_goes_on() {
  let mut game = standard();
  play_all(&mut game, "f2f3 e7e5 g2g4 d8h4");
  assert_eq!(game.play(mv("a2a3")), Err(PlayError::GameOver));
  assert!(game.undo());
  assert_eq!(game.status(), Status::Ongoing);
  // The mate can be played again, since that only puts back what was there.
  assert!(game.redo());
  assert_eq!(
    game.status(),
    Status::Checkmate {
      winner: Color::Black
    }
  );
  assert!(game.undo());
  play_all(&mut game, "d7d6 a2a3");
  assert_eq!(sans(&game), ["f3", "e5", "g4", "d6", "a3"]);
}

#[derive(Debug, Clone)]
enum Command {
  /// Play one of the legal moves.
  Play(prop::sample::Index),
  /// Try a move that no position allows.
  Misplay,
  Undo,
  Redo,
}

fn command() -> impl Strategy<Value = Command> {
  prop_oneof![
    4 => any::<prop::sample::Index>().prop_map(Command::Play),
    1 => Just(Command::Misplay),
    2 => Just(Command::Undo),
    1 => Just(Command::Redo),
  ]
}

proptest! {
  #![proptest_config(ProptestConfig::with_cases(128))]

  /// Whatever is played, taken back and played again, the game stands where the same moves
  /// made one by one on a position leave it. Its revision goes up by one each time something
  /// changes, and a command that changes nothing leaves the whole game as it was.
  #[test]
  fn the_record_follows_what_is_played_taken_back_and_played_again(
    number in 0..960_u16,
    commands in prop::collection::vec(command(), 0..80),
  ) {
    let id = ScharnaglId::try_from(number).expect("a number from 0 to 959");
    let mut game = Game::new(Position::start(id));
    // The same game kept the plain way: the position after each move made, the start first,
    // and how many of the moves stand.
    let mut positions = vec![Position::start(id)];
    let mut live = 0;
    let mut revision = 0;
    for command in commands {
      let before = game.clone();
      let changed = match command {
        Command::Play(pick) => {
          let moves = positions[live].legal_moves();
          if moves.is_empty() || game.status() != Status::Ongoing {
            false
          } else {
            let mv = *pick.get(&moves);
            let after = positions[live].play(mv).expect("a move from the list of legal ones");
            prop_assert_eq!(game.play(mv).map(|played| played.after), Ok(after));
            positions.truncate(live + 1);
            positions.push(after);
            live += 1;
            true
          }
        }
        Command::Misplay => {
          // No piece moves to the square it stands on.
          prop_assert!(game.play(mv("a1a1")).is_err());
          false
        }
        Command::Undo => {
          let undone = game.undo();
          prop_assert_eq!(undone, live > 0);
          live -= usize::from(undone);
          undone
        }
        Command::Redo => {
          let redone = game.redo();
          prop_assert_eq!(redone, live + 1 < positions.len());
          live += usize::from(redone);
          redone
        }
      };
      if changed {
        revision += 1;
      } else {
        prop_assert_eq!(&game, &before);
      }
      prop_assert_eq!(game.revision(), revision);
      prop_assert_eq!(game.ply(), live);
      prop_assert_eq!(*game.position(), positions[live]);
      prop_assert_eq!(game.can_undo(), live > 0);
      prop_assert_eq!(game.can_redo(), live + 1 < positions.len());
      prop_assert_eq!(
        game.moves().iter().map(|played| played.after).collect::<Vec<Position>>(),
        positions[1..=live].to_vec()
      );
    }
  }
}
