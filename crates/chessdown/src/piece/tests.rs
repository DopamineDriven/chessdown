use super::*;

/// The twelve pieces as a FEN writes them: upper case for White, lower for Black.
const LETTERS: [(char, Color, Role); 12] = [
  ('P', Color::White, Role::Pawn),
  ('N', Color::White, Role::Knight),
  ('B', Color::White, Role::Bishop),
  ('R', Color::White, Role::Rook),
  ('Q', Color::White, Role::Queen),
  ('K', Color::White, Role::King),
  ('p', Color::Black, Role::Pawn),
  ('n', Color::Black, Role::Knight),
  ('b', Color::Black, Role::Bishop),
  ('r', Color::Black, Role::Rook),
  ('q', Color::Black, Role::Queen),
  ('k', Color::Black, Role::King),
];

#[test]
fn a_piece_is_read_from_its_letter_and_written_back() {
  for (letter, color, role) in LETTERS {
    assert_eq!(
      Piece::from_char(letter),
      Some(Piece { color, role }),
      "{letter}"
    );
    assert_eq!(Piece { color, role }.char(), letter);
  }
}

#[test]
fn a_letter_that_names_no_piece_is_refused() {
  for letter in ['x', 'X', '1', '8', ' ', '/', 'é'] {
    assert_eq!(Piece::from_char(letter), None, "{letter:?}");
  }
}

#[test]
fn each_color_faces_the_other_from_its_own_back_rank() {
  assert_eq!(!Color::White, Color::Black);
  assert_eq!(!Color::Black, Color::White);
  assert_eq!(Color::White.back_rank(), Rank::First);
  assert_eq!(Color::Black.back_rank(), Rank::Eighth);
}
