use proptest::prelude::*;

use super::*;
use crate::error::{FenError, PgnError, SanError};
use crate::game::{DrawReason, Status};
use crate::moves::Move;
use crate::piece::Color;
use crate::position::Position;
use crate::start::ScharnaglId;

fn read(fen: &str) -> Position {
  fen.parse().expect(fen)
}

fn mv(text: &str) -> Move {
  text.parse().expect(text)
}

fn standard() -> Game {
  Game::new(Position::start(ScharnaglId::STANDARD))
}

/// A game from a position, with moves played that are written as an engine writes them.
fn played(mut game: Game, moves: &str) -> Game {
  for text in moves.split_whitespace() {
    if let Err(refused) = game.play(mv(text)) {
      panic!("{text}: {refused}");
    }
  }
  game
}

fn games(text: &str) -> Vec<Result<PgnGame, PgnError>> {
  PgnReader::new(text).collect()
}

/// The one game a text holds.
fn one(text: &str) -> PgnGame {
  let mut games = games(text);
  assert_eq!(games.len(), 1, "{text}");
  games.remove(0).expect(text)
}

fn ucis(game: &Game) -> Vec<String> {
  game
    .moves()
    .iter()
    .map(|played| played.mv.to_string())
    .collect()
}

fn tags<const N: usize>(pairs: [(&str, &str); N]) -> Vec<(String, String)> {
  pairs
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value.to_owned()))
    .collect()
}

#[test]
fn a_game_is_written_with_the_seven_tags_its_start_and_its_moves() {
  let game = played(standard(), "e2e4 e7e5 g1f3");
  assert_eq!(
    game.pgn(&[("White", "Ada"), ("Black", "Bob")]),
    "[Event \"?\"]\n\
     [Site \"?\"]\n\
     [Date \"????.??.??\"]\n\
     [Round \"?\"]\n\
     [White \"Ada\"]\n\
     [Black \"Bob\"]\n\
     [Result \"*\"]\n\
     [Variant \"Chess960\"]\n\
     [SetUp \"1\"]\n\
     [FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1\"]\n\
     \n\
     1. e4 e5 2. Nf3 *\n"
  );
}

#[test]
fn a_game_with_no_move_yet_is_written_with_its_start_and_no_moves() {
  assert!(standard().pgn(&[]).ends_with("w HAha - 0 1\"]\n\n*\n"));
}

/// The line of a PGN that holds its result tag, and its last line, where the moves end.
fn result_and_last_line(pgn: &str) -> (&str, &str) {
  let result = pgn
    .lines()
    .find(|line| line.starts_with("[Result "))
    .expect("a result tag");
  (result, pgn.lines().last().expect("a last line"))
}

#[test]
fn the_board_gives_the_result_when_it_has_decided_one() {
  let black_mates = played(standard(), "f2f3 e7e5 g2g4 d8h4");
  assert_eq!(
    result_and_last_line(&black_mates.pgn(&[])),
    ("[Result \"0-1\"]", "1. f3 e5 2. g4 Qh4# 0-1")
  );
  let white_mates = played(Game::new(read("6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1")), "a1a8");
  assert_eq!(
    result_and_last_line(&white_mates.pgn(&[])),
    ("[Result \"1-0\"]", "1. Ra8# 1-0")
  );
  let stalemate = played(Game::new(read("7k/8/6K1/8/8/8/8/5Q2 w - - 0 1")), "f1f7");
  assert_eq!(
    result_and_last_line(&stalemate.pgn(&[])),
    ("[Result \"1/2-1/2\"]", "1. Qf7 1/2-1/2")
  );
}

#[test]
fn the_caller_gives_the_result_of_a_game_that_ended_away_from_the_board() {
  let game = played(standard(), "e2e4");
  assert_eq!(
    result_and_last_line(&game.pgn(&[("Result", "0-1")])),
    ("[Result \"0-1\"]", "1. e4 0-1")
  );
  // A result is one of four. Anything else is not written, and the board's is.
  let pgn = game.pgn(&[("Result", "White resigned")]);
  assert_eq!(result_and_last_line(&pgn), ("[Result \"*\"]", "1. e4 *"));
  assert!(!pgn.contains("resigned"));
}

#[test]
fn a_game_that_starts_with_black_to_move_numbers_its_first_move_with_three_dots() {
  let game = played(
    Game::new(read("4k3/8/8/8/8/8/8/4K2R b H - 0 7")),
    "e8d8 h1h2 d8c8",
  );
  assert_eq!(game.pgn(&[]).lines().last(), Some("7... Kd8 8. Rh2 Kc8 *"));
}

#[test]
fn other_tags_follow_in_the_order_given_and_the_start_is_always_the_games_own() {
  let game = played(standard(), "e2e4");
  let pgn = game.pgn(&[
    ("TimeControl", "180"),
    ("White", "A \"quoted\" \\ name"),
    ("FEN", "another position"),
    ("Variant", "Standard"),
    ("SetUp", "0"),
    ("Termination", "won on time"),
  ]);
  assert_eq!(
    pgn,
    "[Event \"?\"]\n\
     [Site \"?\"]\n\
     [Date \"????.??.??\"]\n\
     [Round \"?\"]\n\
     [White \"A \\\"quoted\\\" \\\\ name\"]\n\
     [Black \"?\"]\n\
     [Result \"*\"]\n\
     [Variant \"Chess960\"]\n\
     [SetUp \"1\"]\n\
     [FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1\"]\n\
     [TimeControl \"180\"]\n\
     [Termination \"won on time\"]\n\
     \n\
     1. e4 *\n"
  );
}

#[test]
fn the_moves_are_written_on_lines_of_less_than_eighty_columns() {
  let game = played(
    standard(),
    "g1f3 g8f6 f3g1 f6g8 g1f3 g8f6 f3g1 f6g8 b1c3 b8c6 c3b1 c6b8 e2e4 e7e5 \
     d2d4 d7d5 g1f3 g8f6 f3g1 f6g8",
  );
  let pgn = game.pgn(&[]);
  let moves: Vec<&str> = pgn.lines().skip_while(|line| !line.is_empty()).collect();
  assert_eq!(
    moves,
    [
      "",
      "1. Nf3 Nf6 2. Ng1 Ng8 3. Nf3 Nf6 4. Ng1 Ng8 5. Nc3 Nc6 6. Nb1 Nb8 7. e4 e5 8.",
      "d4 d5 9. Nf3 Nf6 10. Ng1 Ng8 *",
    ]
  );
  // White's eighth move would have ended the first line in its eightieth column.
  assert_eq!(format!("{} d4", moves[1]).len(), 80);
  assert!(moves.iter().all(|line| line.len() < 80));
}

#[test]
fn a_game_is_read_as_chess_com_writes_one_through_its_api() {
  // Every move is followed by the clock, Black's moves are numbered again, and the position
  // the game reached is given with the rights to castle spelled as ordinary chess spells them.
  let read = one(
    "[Event \"Live Chess - Chess960\"]\n\
     [Site \"Chess.com\"]\n\
     [Date \"2026.12.01\"]\n\
     [Round \"-\"]\n\
     [White \"Ada\"]\n\
     [Black \"Bob\"]\n\
     [Result \"1-0\"]\n\
     [Variant \"Chess960\"]\n\
     [SetUp \"1\"]\n\
     [FEN \"bbqnnrkr/pppppppp/8/8/8/8/PPPPPPPP/BBQNNRKR w HFhf - 0 1\"]\n\
     [CurrentPosition \"bbqn1rkr/pppp1ppp/5n2/4p3/4P3/5N2/PPPP1PPP/BBQN1RKR w KQkq - 2 3\"]\n\
     [Termination \"Ada won by resignation\"]\n\
     \n\
     1. e4 {[%clk 0:02:59.6]} 1... e5 {[%clk 0:02:58.1]} 2. Nf3 {[%clk 0:02:57]} 2... Nf6 \
     {[%clk 0:02:55.9]} 1-0\n",
  );
  assert_eq!(ucis(&read.game), ["e2e4", "e7e5", "e1f3", "e8f6"]);
  assert_eq!(
    read.game.start_id(),
    Some(ScharnaglId::try_from(0).expect("the first start"))
  );
  let reached = read.tag("CurrentPosition").expect("the tag");
  assert_eq!(*read.game.position(), reached.parse().expect(reached));
  // The game was resigned. The board does not know, and the tag is kept as it was given.
  assert_eq!(read.game.status(), Status::Ongoing);
  assert_eq!(read.tag("Result"), Some("1-0"));
  assert_eq!(read.tags.len(), 12);
  assert_eq!(
    read.tags.first(),
    Some(&("Event".to_owned(), "Live Chess - Chess960".to_owned()))
  );
  assert_eq!(read.tag("Termination"), Some("Ada won by resignation"));
  assert_eq!(read.tag("Opening"), None);
}

#[test]
fn a_game_is_read_as_chess_com_copies_one_out_of_its_app() {
  // Eight tags, no clocks, and a mark after a move for what a reviewer thought of it.
  let read = one(
    "[White \"Ada\"]\n\
     [Black \"Bob\"]\n\
     [Result \"0-1\"]\n\
     [Variant \"Chess960\"]\n\
     [WhiteElo \"1500\"]\n\
     [BlackElo \"1500\"]\n\
     [SetUp \"1\"]\n\
     [FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1\"]\n\
     \n\
     1. f3 $2 e5 2. g4 $4 Qh4# $1 0-1\n",
  );
  assert_eq!(ucis(&read.game), ["f2f3", "e7e5", "g2g4", "d8h4"]);
  assert_eq!(read.game.start_id(), Some(ScharnaglId::STANDARD));
  assert_eq!(
    read.game.status(),
    Status::Checkmate {
      winner: Color::Black
    }
  );
  assert_eq!(read.tags.len(), 8);
}

#[test]
fn comments_side_lines_marks_and_move_numbers_are_passed_over() {
  // A comment to the end of its line that opens a bracket it never closes. Side lines inside
  // side lines, holding a comment in braces and a comment to the end of its line that each
  // close a bracket they never opened. A comment over two lines. Numbers joined to their
  // moves, and marks joined to theirs.
  let read = one(
    "1. e4 ; the king's pawn (as ever\n\
     e5 (1... c5 2. Nf3 (2. c3 {the Alapin) :} d5) 2... d6 ; the side line ends) or not\n\
     3. d4) 2.Nf3 {a comment\n\
     over two lines} Nc6 3.Bb5!? a6?! *\n",
  );
  assert_eq!(
    ucis(&read.game),
    ["e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6"]
  );
  assert!(read.tags.is_empty());
}

#[test]
fn a_mark_ends_where_its_digits_end() {
  // Nothing has to stand between a mark and the move after it.
  let read = one("1. f3 $2e5 2. g4 $4Qh4# $1 0-1\n");
  assert_eq!(ucis(&read.game), ["f2f3", "e7e5", "g2g4", "d8h4"]);
}

#[test]
fn a_game_with_no_start_given_is_a_game_of_ordinary_chess() {
  let read = one("[Event \"Casual\"]\n\n1. e4 e5 *\n");
  assert_eq!(*read.game.start(), Position::start(ScharnaglId::STANDARD));
  assert_eq!(read.game.start_id(), Some(ScharnaglId::STANDARD));
}

#[test]
fn a_tag_holds_quotes_and_backslashes_behind_a_backslash() {
  let read = one("[White \"A \\\"quoted\\\" \\\\ name\"]\n\n*\n");
  assert_eq!(read.tag("White"), Some("A \"quoted\" \\ name"));
}

#[test]
fn a_tag_named_twice_is_what_it_was_first() {
  let read = one("[White \"Ada\"]\n[White \"Bob\"]\n\n*\n");
  assert_eq!(read.tag("White"), Some("Ada"));
  assert_eq!(read.tags, tags([("White", "Ada"), ("White", "Bob")]));
}

#[test]
fn a_start_given_twice_is_the_first() {
  // Castling short is a move from the first start and not from the second.
  let twice = one(
    "[FEN \"4k3/8/8/8/8/8/8/4K2R w H - 0 1\"]\n\
     [FEN \"4k3/8/8/8/8/8/8/R3K3 w A - 0 1\"]\n\
     \n\
     1. O-O *\n",
  );
  assert_eq!(*twice.game.start(), read("4k3/8/8/8/8/8/8/4K2R w H - 0 1"));
  assert_eq!(ucis(&twice.game), ["e1h1"]);
}

#[test]
fn a_game_may_be_tags_alone() {
  for text in [
    "[Event \"Aborted\"]\n[Result \"*\"]\n\n*\n",
    "[Event \"Aborted\"]\n[Result \"*\"]\n",
  ] {
    let read = one(text);
    assert_eq!(read.game, standard(), "{text:?}");
    assert_eq!(
      read.tags,
      tags([("Event", "Aborted"), ("Result", "*")]),
      "{text:?}"
    );
  }
}

#[test]
fn text_with_no_game_in_it_gives_none() {
  for text in [
    "",
    " \n\t\r\n",
    "{a comment and nothing else}",
    "; a line\n",
  ] {
    assert_eq!(games(text), [], "{text:?}");
  }
}

#[test]
fn a_mark_of_byte_order_before_the_first_tag_is_passed_over() {
  let read = one("\u{feff}[Event \"Casual\"]\n\n1. e4 *\n");
  assert_eq!(read.tags, tags([("Event", "Casual")]));
  assert_eq!(ucis(&read.game), ["e2e4"]);
}

#[test]
fn a_file_holds_many_games_and_one_that_cannot_be_read_does_not_stop_the_rest() {
  let read = games(
    "[Event \"one\"]\n\
     \n\
     1. e4 e5 *\n\
     \n\
     [Event \"two\"]\n\
     \n\
     1. e4 e5 2. Ke3 Nf6 *\n\
     \n\
     [Event \"three\"]\n\
     \n\
     1. d4 1/2-1/2\n",
  );
  assert_eq!(read.len(), 3);
  let first = read[0].as_ref().expect("the first game");
  assert_eq!(first.tag("Event"), Some("one"));
  assert_eq!(ucis(&first.game), ["e2e4", "e7e5"]);
  assert_eq!(
    read[1],
    Err(PgnError::Move {
      line: 7,
      ply: 3,
      source: SanError::Illegal("Ke3".to_owned()),
    })
  );
  let third = read[2].as_ref().expect("the third game");
  assert_eq!(third.tag("Event"), Some("three"));
  assert_eq!(ucis(&third.game), ["d2d4"]);
}

#[test]
fn a_tag_after_moves_begins_the_next_game_whether_or_not_a_result_came_first() {
  let read = games("[Event \"one\"]\n1. e4\n[Event \"two\"]\n1. d4\n");
  assert_eq!(read.len(), 2);
  let moves: Vec<Vec<String>> = read
    .iter()
    .map(|game| ucis(&game.as_ref().expect("a game").game))
    .collect();
  assert_eq!(moves, [["e2e4"], ["d2d4"]]);
  // The tag that ended the first game is the second game's own.
  let events: Vec<Option<&str>> = read
    .iter()
    .map(|game| game.as_ref().expect("a game").tag("Event"))
    .collect();
  assert_eq!(events, [Some("one"), Some("two")]);
}

#[test]
fn a_result_ends_a_game_and_what_follows_is_the_next_one_even_with_no_tags() {
  let read = games("1. e4 e5 * 1. d4 1-0\n");
  let moves: Vec<Vec<String>> = read
    .iter()
    .map(|game| ucis(&game.as_ref().expect("a game").game))
    .collect();
  assert_eq!(moves, [vec!["e2e4", "e7e5"], vec!["d2d4"]]);

  // A game that is refused ends at its result as well.
  let read = games("1. e4 Ke3 * 1. d4 *\n");
  assert_eq!(read.len(), 2);
  assert_eq!(
    read[0],
    Err(PgnError::Move {
      line: 1,
      ply: 2,
      source: SanError::Illegal("Ke3".to_owned()),
    })
  );
  assert_eq!(
    ucis(&read[1].as_ref().expect("the next game").game),
    ["d2d4"]
  );
}

#[test]
fn a_move_number_may_have_no_dot_and_dots_may_stand_alone() {
  // Numbers with no dot, a number joined to Black's move, and dots with no number.
  let read = one("1 e4 e5 2 Nf3 2...Nc6 3.Bb5 ... a6 4. Ba4 ...Nf6 *\n");
  assert_eq!(
    ucis(&read.game),
    [
      "e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6", "b5a4", "g8f6"
    ]
  );
}

#[test]
fn a_move_that_cannot_be_read_is_refused_with_its_line_and_its_number() {
  assert_eq!(
    games("[Event \"Casual\"]\n\n1. e4 e5\n2. Zz9 *\n"),
    [Err(PgnError::Move {
      line: 4,
      ply: 3,
      source: SanError::Unreadable("Zz9".to_owned()),
    })]
  );
}

#[test]
fn a_move_after_the_game_has_ended_is_refused() {
  assert_eq!(
    games("1. f3 e5 2. g4 Qh4# 3. a3 0-1\n"),
    [Err(PgnError::AfterTheEnd {
      line: 1,
      ply: 5,
      san: "a3".to_owned(),
    })]
  );
}

#[test]
fn a_start_that_is_no_position_is_refused() {
  assert_eq!(
    games("[Event \"Casual\"]\n[FEN \"not a position\"]\n\n1. e4 *\n"),
    [Err(PgnError::Start {
      line: 2,
      source: FenError::Fields(3),
    })]
  );
}

#[test]
fn a_comment_or_a_side_line_left_open_is_refused() {
  assert_eq!(
    games("1. e4\n{never closed"),
    [Err(PgnError::Unclosed { line: 2 })]
  );
  assert_eq!(
    games("1. e4 (1. d4 d5\n"),
    [Err(PgnError::Unclosed { line: 1 })]
  );
}

#[test]
fn a_tag_that_is_not_written_as_one_is_refused_and_the_next_game_is_still_read() {
  for broken in [
    "[Event one]",
    "[Event \"one]",
    "[\"one\"]",
    "[Event \"one\"",
    "[Event \"one\" two]",
  ] {
    let read = games(&format!(
      "[Site \"here\"]\n{broken}\n\n1. e4 *\n\n[Event \"next\"]\n\n1. d4 *\n"
    ));
    assert_eq!(read.len(), 2, "{broken}");
    assert_eq!(read[0], Err(PgnError::Tag { line: 2 }), "{broken}");
    let next = read[1].as_ref().expect("the next game");
    assert_eq!(next.tag("Event"), Some("next"), "{broken}");
    assert_eq!(ucis(&next.game), ["d2d4"], "{broken}");
  }
}

#[test]
fn a_draw_the_board_decides_is_read_to_its_end() {
  let read = one("[FEN \"7k/8/6K1/8/8/8/8/5Q2 w - - 0 1\"]\n\n1. Qf7 1/2-1/2\n");
  assert_eq!(read.game.status(), Status::Draw(DrawReason::Stalemate));
  assert_eq!(read.game.start_id(), None);
}

proptest! {
  #![proptest_config(ProptestConfig::with_cases(64))]

  /// A game of random moves from any start, written and read back, is the same game, and
  /// writing it again gives the same text.
  #[test]
  fn a_game_written_and_read_back_is_the_same_game(
    number in 0..960_u16,
    picks in prop::collection::vec(any::<prop::sample::Index>(), 0..80),
  ) {
    let id = ScharnaglId::try_from(number).expect("a number from 0 to 959");
    let mut game = Game::new(Position::start(id));
    for pick in picks {
      if game.status() != Status::Ongoing {
        break;
      }
      let moves = game.position().legal_moves();
      prop_assert!(game.play(*pick.get(&moves)).is_ok());
    }
    let written = game.pgn(&[("White", "Ada"), ("Annotator", "a \"test\"")]);
    let mut read = PgnReader::new(&written);
    let back = match read.next() {
      Some(Ok(back)) => back,
      other => return Err(TestCaseError::fail(format!("{other:?} from {written}"))),
    };
    prop_assert_eq!(read.next(), None);
    prop_assert_eq!(&back.game, &game);
    prop_assert_eq!(back.tag("White"), Some("Ada"));
    prop_assert_eq!(back.tag("Annotator"), Some("a \"test\""));
    let given: Vec<(&str, &str)> = back
      .tags
      .iter()
      .map(|(name, value)| (name.as_str(), value.as_str()))
      .collect();
    prop_assert_eq!(back.game.pgn(&given), written);
  }
}
