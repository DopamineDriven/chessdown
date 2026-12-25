use proptest::prelude::*;

use super::*;
use crate::castling::Wing;
use crate::error::IllegalMove;
use crate::start::ScharnaglId;
use crate::testing::at;

fn read(fen: &str) -> Position {
  fen.parse().expect(fen)
}

fn mv(text: &str) -> Move {
  text.parse().expect(text)
}

fn described(fen: &str, text: &str) -> Described {
  read(fen).describe(mv(text)).expect(text)
}

/// Castles of each shape: the position, the move, the wing, where the king lands, where the
/// rook lands, and the position Stockfish 19 gives after it. The last is from a game, and reads
/// as castling long in ordinary chess though the rook starts on c8.
const CASTLES: [(&str, &str, Wing, &str, &str, &str); 5] = [
  (
    "4k3/8/8/8/8/8/8/6KR w H - 0 1",
    "g1h1",
    Wing::King,
    "g1",
    "f1",
    "4k3/8/8/8/8/8/8/5RK1 b - - 1 1",
  ),
  (
    "4k3/8/8/8/8/8/8/3RK3 w D - 0 1",
    "e1d1",
    Wing::Queen,
    "c1",
    "d1",
    "4k3/8/8/8/8/8/8/2KR4 b - - 1 1",
  ),
  (
    "4k3/8/8/8/8/8/8/5KR1 w G - 0 1",
    "f1g1",
    Wing::King,
    "g1",
    "f1",
    "4k3/8/8/8/8/8/8/5RK1 b - - 1 1",
  ),
  (
    "4k3/8/8/8/8/8/8/4K2R w H - 0 1",
    "e1h1",
    Wing::King,
    "g1",
    "f1",
    "4k3/8/8/8/8/8/8/5RK1 b - - 1 1",
  ),
  (
    "q1r1k1br/pp1pp2p/4n1pQ/2p1b3/2P5/1P4P1/P2PPP1P/2RNKNBR b HChc - 0 6",
    "e8c8",
    Wing::Queen,
    "c8",
    "d8",
    "q1kr2br/pp1pp2p/4n1pQ/2p1b3/2P5/1P4P1/P2PPP1P/2RNKNBR w HC - 1 7",
  ),
];

#[test]
fn a_castle_says_where_its_king_and_its_rook_go() {
  for (fen, text, wing, king_to, rook_to, after) in CASTLES {
    let castle = described(fen, text);
    assert_eq!(castle.mv, mv(text), "{fen}");
    assert_eq!(
      castle.kind,
      MoveKind::Castle {
        wing,
        king_to: at(king_to),
        rook_from: mv(text).to,
        rook_to: at(rook_to),
      },
      "{fen}"
    );
    assert_eq!(castle.role, Role::King, "{fen}");
    assert_eq!(castle.captured, None, "{fen}");
    assert_eq!(
      castle.san,
      match wing {
        Wing::King => "O-O",
        Wing::Queen => "O-O-O",
      },
      "{fen}"
    );
    assert_eq!(castle.after, read(after), "{fen}");
  }
}

#[test]
fn a_pawn_taken_in_passing_is_named_by_the_square_it_stood_on() {
  // White's one legal move here is to block on f4, and Black's pawn takes it in passing on f3,
  // which mates: the queen on h6 then looks down to c1.
  let before = read("brkbn1rn/pppppp1p/7q/8/3PP1p1/6N1/PPP2PPP/BRKBNQR1 w GBgb - 2 4")
    .play(mv("f2f4"))
    .expect("f2f4");
  let taking = before.describe(mv("g4f3")).expect("g4f3");
  assert_eq!(taking.kind, MoveKind::EnPassant { pawn: at("f4") });
  assert_eq!(taking.role, Role::Pawn);
  assert_eq!(taking.captured, Some(Role::Pawn));
  assert_eq!(taking.san, "gxf3#");
  assert_eq!(
    taking.after,
    read("brkbn1rn/pppppp1p/7q/8/3PP3/5pN1/PPP3PP/BRKBNQR1 w GBgb - 0 5")
  );
}

#[test]
fn any_other_move_is_a_normal_one() {
  let fen = "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8";
  let promotion = described(fen, "d7c8n");
  assert_eq!(promotion.kind, MoveKind::Normal);
  assert_eq!(promotion.role, Role::Pawn);
  assert_eq!(promotion.captured, Some(Role::Bishop));
  assert_eq!(promotion.mv.promotion, Some(Role::Knight));
  assert_eq!(promotion.san, "dxc8=N");

  // A pawn that moves two squares is normal as well, whether or not it can then be taken.
  let two = described(fen, "a2a4");
  assert_eq!((two.kind, two.captured), (MoveKind::Normal, None));
  assert_eq!(two.san, "a4");

  let knight = described(fen, "e2d4");
  assert_eq!(
    (knight.kind, knight.role, knight.captured),
    (MoveKind::Normal, Role::Knight, None)
  );
  assert_eq!(knight.san, "Nd4");
}

#[test]
fn a_move_the_position_does_not_allow_is_not_described() {
  let position = read("4k3/8/8/8/8/8/8/4K2R w H - 0 1");
  assert_eq!(position.describe(mv("e1e3")), Err(IllegalMove(mv("e1e3"))));
}

#[test]
fn a_line_of_moves_is_told_as_far_as_it_can_be_played() {
  let start = Position::start(ScharnaglId::STANDARD);
  let line = start.described_line(&[mv("e2e4"), mv("e7e5"), mv("g1f3")]);
  let sans: Vec<&str> = line.iter().map(|told| told.san.as_str()).collect();
  assert_eq!(sans, ["e4", "e5", "Nf3"]);
  // Each move is told in the position the one before it gave.
  assert_eq!(
    line[2].after,
    read("rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2")
  );
  // A move that cannot be played ends the line, and what was told before it stands.
  let stopped = start.described_line(&[mv("e2e4"), mv("e2e4"), mv("e7e5")]);
  assert_eq!(stopped, line[..1]);
  assert!(start.described_line(&[mv("e2e5"), mv("e7e5")]).is_empty());
  assert!(start.described_line(&[]).is_empty());
}

proptest! {
  #![proptest_config(ProptestConfig::with_cases(64))]

  /// In every position of a random game, the moves described are the legal moves, in their
  /// order. The one the game goes on with is written as `san` writes it, gives the position
  /// `play` gives, and is the same described alone.
  #[test]
  fn the_legal_moves_are_described_as_san_and_play_have_them(
    number in 0..960_u16,
    picks in prop::collection::vec(any::<prop::sample::Index>(), 0..60),
  ) {
    let id = ScharnaglId::try_from(number).expect("a number from 0 to 959");
    let mut position = Position::start(id);
    for pick in picks {
      let described = position.described_moves();
      let moves = position.legal_moves();
      prop_assert_eq!(
        described.iter().map(|described| described.mv).collect::<Vec<Move>>(),
        moves.to_vec()
      );
      if described.is_empty() {
        break;
      }
      let picked = pick.get(&described);
      prop_assert_eq!(Ok(picked.san.clone()), position.san(picked.mv));
      prop_assert_eq!(Ok(picked.after), position.play(picked.mv));
      prop_assert_eq!(Ok(picked.clone()), position.describe(picked.mv));
      position = picked.after;
    }
  }
}
