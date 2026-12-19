use super::*;
use crate::testing::{at, set, squares};

#[test]
fn a_set_holds_the_squares_put_in_it_and_no_others() {
  let held = set(["a1", "e4", "h8"]);
  for inside in squares(["a1", "e4", "h8"]) {
    assert!(held.contains(inside), "{inside}");
  }
  for outside in squares(["b1", "h1", "a8", "e5", "d4"]) {
    assert!(!held.contains(outside), "{outside}");
  }
  assert_eq!(held.count(), 3);
  assert!(!held.is_empty());
  assert!(Bitboard::EMPTY.is_empty());
}

#[test]
fn taking_a_square_out_leaves_the_rest() {
  let left = set(["a1", "e4", "h8"]).without(at("e4"));
  assert_eq!(left, set(["a1", "h8"]));
  // A square that was never in is no loss.
  assert_eq!(left.without(at("c3")), left);
}

#[test]
fn squares_come_out_along_each_rank_from_a1_to_h8() {
  let held = set(["h8", "b2", "a1", "h1", "a2"]);
  assert_eq!(
    held.collect::<Vec<_>>(),
    squares(["a1", "h1", "a2", "b2", "h8"])
  );
  assert_eq!(held.first(), Some(at("a1")));
  assert_eq!(held.last(), Some(at("h8")));
  assert_eq!(Bitboard::EMPTY.first(), None);
  assert_eq!(Bitboard::EMPTY.last(), None);
}

#[test]
fn a_rank_is_its_eight_squares() {
  assert_eq!(
    Bitboard::rank(Rank::First).collect::<Vec<_>>(),
    squares(["a1", "b1", "c1", "d1", "e1", "f1", "g1", "h1"])
  );
  assert_eq!(
    Bitboard::rank(Rank::Eighth).collect::<Vec<_>>(),
    squares(["a8", "b8", "c8", "d8", "e8", "f8", "g8", "h8"])
  );
}

#[test]
fn two_sets_join_and_meet() {
  let left = set(["a1", "e4"]);
  let right = set(["e4", "h8"]);
  assert_eq!(left | right, set(["a1", "e4", "h8"]));
  assert_eq!(left & right, set(["e4"]));
}
