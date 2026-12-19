use super::*;
use crate::testing::{at, set};

#[test]
fn a_knight_reaches_eight_squares_and_fewer_from_a_corner() {
  assert_eq!(
    knight(at("e4")),
    set(["d2", "f2", "c3", "g3", "c5", "g5", "d6", "f6"])
  );
  assert_eq!(knight(at("a1")), set(["c2", "b3"]));
  assert_eq!(knight(at("h8")), set(["f7", "g6"]));
  assert_eq!(knight(at("h4")), set(["g2", "f3", "f5", "g6"]));
}

#[test]
fn a_king_reaches_the_squares_around_it() {
  assert_eq!(
    king(at("e4")),
    set(["d3", "e3", "f3", "d4", "f4", "d5", "e5", "f5"])
  );
  assert_eq!(king(at("a1")), set(["b1", "a2", "b2"]));
  assert_eq!(king(at("h8")), set(["g7", "h7", "g8"]));
}

#[test]
fn a_pawn_attacks_the_two_squares_ahead_of_it_to_either_side() {
  assert_eq!(pawn(Color::White, at("e4")), set(["d5", "f5"]));
  assert_eq!(pawn(Color::Black, at("e4")), set(["d3", "f3"]));
  // From the edge there is only one side to attack.
  assert_eq!(pawn(Color::White, at("a2")), set(["b3"]));
  assert_eq!(pawn(Color::Black, at("h7")), set(["g6"]));
}

#[test]
fn a_rook_sees_along_its_rank_and_file_as_far_as_the_first_piece() {
  assert_eq!(
    rook(at("a1"), Bitboard::EMPTY),
    set([
      "b1", "c1", "d1", "e1", "f1", "g1", "h1", "a2", "a3", "a4", "a5", "a6", "a7", "a8"
    ])
  );
  // The first piece each way is seen, since it may be one to take. Nothing past it is.
  assert_eq!(
    rook(at("d4"), set(["d4", "d6", "b4", "d8", "a4"])),
    set([
      "d5", "d6", "d3", "d2", "d1", "c4", "b4", "e4", "f4", "g4", "h4"
    ])
  );
}

#[test]
fn a_bishop_sees_along_its_diagonals_as_far_as_the_first_piece() {
  assert_eq!(
    bishop(at("c1"), Bitboard::EMPTY),
    set(["b2", "a3", "d2", "e3", "f4", "g5", "h6"])
  );
  assert_eq!(
    bishop(at("d4"), set(["d4", "f6", "b2", "h8", "a1"])),
    set(["e5", "f6", "c3", "b2", "c5", "b6", "a7", "e3", "f2", "g1"])
  );
}
