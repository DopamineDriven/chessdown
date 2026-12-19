use super::*;

fn read(fen: &str) -> Position {
  fen.parse().expect(fen)
}

/// Positions with whether `chess.js` 1.4.0 says neither side has the pieces to mate.
const MATERIAL: [(&str, &str, bool); 19] = [
  ("Bare kings", "8/8/4k3/8/8/4K3/8/8 w - - 0 1", true),
  ("A knight", "8/8/4k3/8/8/4KN2/8/8 w - - 0 1", true),
  ("A bishop", "8/8/4k3/8/8/4KB2/8/8 w - - 0 1", true),
  ("Black's knight", "8/8/4kn2/8/8/4K3/8/8 w - - 0 1", true),
  ("Black's bishop", "8/8/4kb2/8/8/4K3/8/8 b - - 0 1", true),
  (
    "A bishop each, both on dark squares",
    "8/8/4kb2/8/8/4K1B1/8/8 w - - 0 1",
    true,
  ),
  (
    "A bishop each, on squares of different colors",
    "8/8/4kb2/8/8/4KB2/8/8 w - - 0 1",
    false,
  ),
  (
    "Two bishops on light squares",
    "8/8/4k3/8/8/3BKB2/8/8 w - - 0 1",
    true,
  ),
  (
    "Three bishops on light squares",
    "6b1/8/4k3/8/8/3BKB2/8/8 w - - 0 1",
    true,
  ),
  (
    "Two bishops on squares of different colors",
    "8/8/4k3/8/8/3BK1B1/8/8 w - - 0 1",
    false,
  ),
  (
    "Three bishops, one of them on a dark square",
    "8/8/4kb2/8/8/3BKB2/8/8 w - - 0 1",
    false,
  ),
  ("Two knights", "8/8/4k3/8/8/4KNN1/8/8 w - - 0 1", false),
  ("A knight each", "8/8/4kn2/8/8/4KN2/8/8 w - - 0 1", false),
  (
    "A bishop against a knight",
    "8/8/4kn2/8/8/4KB2/8/8 w - - 0 1",
    false,
  ),
  (
    "A bishop and a knight",
    "8/8/4k3/8/8/3NKB2/8/8 w - - 0 1",
    false,
  ),
  ("A pawn", "8/8/4k3/8/8/4KP2/8/8 w - - 0 1", false),
  ("Black's pawn", "8/4p3/4k3/8/8/4K3/8/8 w - - 0 1", false),
  ("A rook", "8/8/4k3/8/8/4KR2/8/8 w - - 0 1", false),
  ("Black's queen", "8/8/3qk3/8/8/4K3/8/8 w - - 0 1", false),
];

#[test]
fn the_pieces_say_whether_anyone_can_still_mate() {
  for (name, fen, nobody_can) in MATERIAL {
    assert_eq!(
      read(fen).is_insufficient_material(),
      nobody_can,
      "{name}: {fen}"
    );
  }
}

#[test]
fn the_counters_are_no_part_of_which_position_it_is() {
  let position = read("4k3/8/8/8/8/8/8/4K2R w H - 0 1");
  assert!(position.same_position(&position));
  assert!(position.same_position(&read("4k3/8/8/8/8/8/8/4K2R w H - 12 30")));
}

#[test]
fn a_piece_the_turn_a_right_and_a_pawn_to_take_in_passing_each_make_another_position() {
  let position = read("4k3/8/8/8/8/8/8/4K2R w H - 0 1");
  for (what, other) in [
    ("a piece", "4k3/8/8/8/8/8/7R/4K3 w - - 0 1"),
    ("the turn", "4k3/8/8/8/8/8/8/4K2R b H - 0 1"),
    ("a right to castle", "4k3/8/8/8/8/8/8/4K2R w - - 0 1"),
  ] {
    assert!(!position.same_position(&read(other)), "{what}");
  }
  // Black's pawn on d4 can take the pawn that has just passed e3, and then cannot.
  let passing = read("8/8/8/5k2/3pP3/8/8/4K3 b - e3 0 1");
  assert!(!passing.same_position(&read("8/8/8/5k2/3pP3/8/8/4K3 b - - 0 1")));
}
