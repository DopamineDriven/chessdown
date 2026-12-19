use std::collections::HashSet;

use super::*;
use crate::error::InvalidScharnaglId;
use crate::piece::{Color, Piece, Role};
use crate::position::Position;
use crate::square::{File, Rank, Square};

fn id(number: u16) -> ScharnaglId {
  ScharnaglId::try_from(number).expect("a number from 0 to 959")
}

fn read(fen: &str) -> Position {
  fen.parse().expect(fen)
}

#[test]
fn the_numbers_from_0_to_959_name_a_start_and_no_other_does() {
  assert_eq!(ScharnaglId::try_from(0).map(ScharnaglId::get), Ok(0));
  assert_eq!(ScharnaglId::try_from(959).map(ScharnaglId::get), Ok(959));
  assert_eq!(ScharnaglId::try_from(960), Err(InvalidScharnaglId(960)));
  assert_eq!(
    ScharnaglId::try_from(u16::MAX),
    Err(InvalidScharnaglId(u16::MAX))
  );
}

/// The two ends of Scharnagl's table and the start of ordinary chess, which everyone who
/// numbers the starts agrees on.
const KNOWN: [(u16, &str); 3] = [
  (
    0,
    "bbqnnrkr/pppppppp/8/8/8/8/PPPPPPPP/BBQNNRKR w HFhf - 0 1",
  ),
  (
    518,
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1",
  ),
  (
    959,
    "rkrnnqbb/pppppppp/8/8/8/8/PPPPPPPP/RKRNNQBB w CAca - 0 1",
  ),
];

#[test]
fn a_number_gives_the_start_the_table_has_for_it() {
  for (number, fen) in KNOWN {
    assert_eq!(Position::start(id(number)).to_string(), fen);
  }
  assert_eq!(ScharnaglId::STANDARD, id(518));
}

#[test]
fn every_start_is_the_one_cozy_chess_gives_for_its_number() {
  for number in 0..960 {
    let theirs = cozy_chess::Board::chess960_startpos(u32::from(number));
    assert_eq!(
      Position::start(id(number)).to_string(),
      format!("{theirs:#}"),
      "{number}"
    );
  }
}

#[test]
fn the_960_numbers_name_960_different_starts() {
  let starts: HashSet<String> = (0..960)
    .map(|number| Position::start(id(number)).to_string())
    .collect();
  assert_eq!(starts.len(), 960);
}

#[test]
fn every_start_keeps_the_rules_of_chess960() {
  for number in 0..960 {
    let position = Position::start(id(number));
    let on = |file, rank| position.piece_at(Square::new(file, rank));
    let files_of = |role| {
      File::ALL
        .into_iter()
        .filter(|file| on(*file, Rank::First).is_some_and(|piece| piece.role == role))
        .map(File::index)
        .collect::<Vec<_>>()
    };

    let [dark_or_light, other] = files_of(Role::Bishop)[..] else {
      panic!("{number} does not have two bishops");
    };
    assert_ne!(
      dark_or_light % 2,
      other % 2,
      "{number}: bishops on one color"
    );
    let ([queen_side, king_side], [king]) = (&files_of(Role::Rook)[..], &files_of(Role::King)[..])
    else {
      panic!("{number} does not have two rooks and a king");
    };
    assert!(
      queen_side < king && king < king_side,
      "{number}: king outside its rooks"
    );
    assert_eq!(files_of(Role::Queen).len(), 1, "{number}");
    assert_eq!(files_of(Role::Knight).len(), 2, "{number}");

    for file in File::ALL {
      let white = on(file, Rank::First).expect("a piece on every square of the first rank");
      assert_eq!(white.color, Color::White);
      // Black's pieces face White's, file for file.
      assert_eq!(
        on(file, Rank::Eighth),
        Some(Piece {
          color: Color::Black,
          role: white.role
        })
      );
      let pawn = |color| {
        Some(Piece {
          color,
          role: Role::Pawn,
        })
      };
      assert_eq!(on(file, Rank::Second), pawn(Color::White));
      assert_eq!(on(file, Rank::Seventh), pawn(Color::Black));
    }
  }
}

#[test]
fn every_start_reads_back_from_its_own_fen() {
  for number in 0..960 {
    let start = Position::start(id(number));
    assert_eq!(start.to_string().parse(), Ok(start), "{number}");
  }
}

#[test]
fn a_start_gives_back_its_number() {
  for number in 0..960 {
    assert_eq!(
      ScharnaglId::of(&Position::start(id(number))),
      Some(id(number))
    );
  }
}

/// The back ranks ten games on chess.com started from, with the number worked out by hand for
/// each before any code could say.
const SEEN_IN_GAMES: [(&str, u16); 10] = [
  ("rnqbbnkr", 425),
  ("rbnqnkbr", 428),
  ("qrnkrnbb", 591),
  ("rnnkrqbb", 479),
  ("nrqbbkrn", 329),
  ("qbrnknbr", 492),
  ("brkbnnrq", 753),
  ("brkbnqrn", 817),
  ("qrbbkrnn", 869),
  ("brnbkrnq", 657),
];

#[test]
fn a_start_read_from_a_fen_gives_its_number() {
  for (rank, number) in SEEN_IN_GAMES {
    let fen = format!(
      "{rank}/pppppppp/8/8/8/8/PPPPPPPP/{} w KQkq - 0 1",
      rank.to_ascii_uppercase()
    );
    assert_eq!(ScharnaglId::of(&read(&fen)), Some(id(number)), "{rank}");
  }
}

#[test]
fn a_position_that_is_no_start_has_no_number() {
  for fen in [
    // A start with a move played.
    "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b HAha - 0 1",
    // The pieces of a start, with a right gone, with Black to move, and at move 2.
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAh - 0 1",
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b HAha - 0 1",
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 2",
    // Black's pieces do not face White's.
    "bbqnnrkr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAhf - 0 1",
    // Both bishops on dark squares.
    "bnbqkrnr/pppppppp/8/8/8/8/PPPPPPPP/BNBQKRNR w Hh - 0 1",
    // The king outside its rooks.
    "rrkqbbnn/pppppppp/8/8/8/8/PPPPPPPP/RRKQBBNN w Aa - 0 1",
    // A middle game.
    "5B2/p6p/5pp1/7k/4Np2/7Q/PP4PP/R4RK1 b - - 2 25",
  ] {
    assert_eq!(ScharnaglId::of(&read(fen)), None, "{fen}");
  }
}
