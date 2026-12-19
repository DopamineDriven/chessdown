use std::collections::HashSet;

use super::*;
use crate::testing::at;

/// Squares by name, with the file and rank each one names.
const NAMED: [(&str, File, Rank); 5] = [
  ("a1", File::A, Rank::First),
  ("h1", File::H, Rank::First),
  ("e4", File::E, Rank::Fourth),
  ("a8", File::A, Rank::Eighth),
  ("h8", File::H, Rank::Eighth),
];

#[test]
fn a_square_is_read_from_its_name_and_written_back() {
  for (name, file, rank) in NAMED {
    let square = at(name);
    assert_eq!((square.file(), square.rank()), (file, rank), "{name}");
    assert_eq!(square, Square::new(file, rank), "{name}");
    assert_eq!(square.to_string(), name);
  }
}

#[test]
fn text_that_names_no_square_is_refused() {
  for text in ["", "e", "e9", "e0", "i4", "E4", "e44", " e4", "4e"] {
    assert_eq!(
      text.parse::<Square>(),
      Err(ParseSquareError(text.to_owned())),
      "{text:?}"
    );
  }
}

#[test]
fn the_board_has_sixty_four_squares_each_with_its_own_file_and_rank() {
  let mut seen = HashSet::new();
  for rank in Rank::ALL {
    for file in File::ALL {
      let square = Square::new(file, rank);
      assert_eq!((square.file(), square.rank()), (file, rank));
      seen.insert(square);
    }
  }
  assert_eq!(seen.len(), 64);
}

#[test]
fn a_step_stays_on_the_board_or_gives_no_square() {
  assert_eq!(at("e4").offset(1, 2), Some(at("f6")));
  assert_eq!(at("e4").offset(-4, -3), Some(at("a1")));
  assert_eq!(at("a1").offset(-1, 0), None);
  assert_eq!(at("a1").offset(0, -1), None);
  assert_eq!(at("h8").offset(1, 0), None);
  assert_eq!(at("h8").offset(0, 1), None);
  // One file past the h-file is off the board, and not the a-file of the next rank.
  assert_eq!(at("h4").offset(1, 0), None);
  assert_eq!(at("a5").offset(-1, 0), None);
}
