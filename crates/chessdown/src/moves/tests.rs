use super::*;
use crate::error::{IllegalMove, ParseMoveError};
use crate::piece::Role;
use crate::position::Position;
use crate::testing::at;

fn read(fen: &str) -> Position {
  fen.parse().expect(fen)
}

fn mv(text: &str) -> Move {
  text.parse().expect(text)
}

fn sorted(moves: impl IntoIterator<Item = String>) -> Vec<String> {
  let mut moves: Vec<String> = moves.into_iter().collect();
  moves.sort();
  moves
}

/// A position's legal moves as text, in order of their text.
fn legal(fen: &str) -> Vec<String> {
  sorted(read(fen).legal_moves().iter().map(Move::to_string))
}

#[test]
fn a_move_is_written_as_its_two_squares_and_what_a_pawn_becomes() {
  for text in ["e2e4", "g1h1", "a7a8q", "a7b8n", "h2h1r", "b2a1b"] {
    assert_eq!(mv(text).to_string(), text);
  }
  let promotion = mv("a7b8n");
  assert_eq!(
    (promotion.from, promotion.to, promotion.promotion),
    (at("a7"), at("b8"), Some(Role::Knight))
  );
  assert_eq!(mv("e2e4").promotion, None);
}

#[test]
fn text_that_is_no_move_is_refused() {
  for text in [
    "", "e2", "e2e", "e2e9", "i2e4", "e2e4x", "E2E4", "e2e4qq", "e2-e4",
    // A pawn becomes a queen, rook, bishop or knight, and nothing else.
    "e7e8k", "e7e8p",
  ] {
    assert_eq!(
      text.parse::<Move>(),
      Err(ParseMoveError(text.to_owned())),
      "{text:?}"
    );
  }
}

/// Positions with every legal move, as Stockfish 19 lists them with `UCI_Chess960` on. A castle
/// is written as the king's square and then the rook's.
const LEGAL: [(&str, &str, &str); 22] = [
  (
    "Castle blocked by a piece between",
    "4k3/8/8/8/8/8/8/4KN1R w H - 0 1",
    "f1d2 f1h2 f1e3 f1g3 h1g1 h1h2 h1h3 h1h4 h1h5 h1h6 h1h7 h1h8 e1d1 e1d2 e1e2 e1f2",
  ),
  (
    "Castle blocked on the king's landing square",
    "4k3/8/8/8/8/8/8/4K1NR w H - 0 1",
    "g1e2 g1f3 g1h3 h1h2 h1h3 h1h4 h1h5 h1h6 h1h7 h1h8 e1d1 e1f1 e1d2 e1e2 e1f2",
  ),
  (
    "Rook-only castle blocked on the rook's landing square",
    "4k3/8/8/8/8/8/8/5NKR w H - 0 1",
    "f1d2 f1h2 f1e3 f1g3 h1h2 h1h3 h1h4 h1h5 h1h6 h1h7 h1h8 g1f2 g1g2 g1h2",
  ),
  (
    "King would cross an attacked square",
    "4k3/8/8/8/8/5r2/8/4K2R w H - 0 1",
    "h1f1 h1g1 h1h2 h1h3 h1h4 h1h5 h1h6 h1h7 h1h8 e1d1 e1e2 e1d2",
  ),
  (
    "King would land on an attacked square",
    "4k3/8/8/8/8/6r1/8/4K2R w H - 0 1",
    "h1f1 h1g1 h1h2 h1h3 h1h4 h1h5 h1h6 h1h7 h1h8 e1d1 e1f1 e1d2 e1e2 e1f2",
  ),
  (
    "King is in check",
    "4k3/8/8/8/8/4r3/8/4K2R w H - 0 1",
    "e1d1 e1f1 e1d2 e1f2",
  ),
  (
    "Only the rook is attacked",
    "4k2r/8/8/8/8/8/8/4K2R w H - 0 1",
    "h1f1 h1g1 h1h2 h1h3 h1h4 h1h5 h1h6 h1h7 h1h8 e1d1 e1f1 e1d2 e1e2 e1f2 e1h1",
  ),
  (
    "Long castle with b1 attacked",
    "1r2k3/8/8/8/8/8/8/R3K3 w A - 0 1",
    "a1b1 a1c1 a1d1 a1a2 a1a3 a1a4 a1a5 a1a6 a1a7 a1a8 e1d1 e1f1 e1d2 e1e2 e1f2 e1a1",
  ),
  (
    "Rook and king with no right",
    "4k3/8/8/8/8/8/8/4K2R w - - 0 1",
    "h1f1 h1g1 h1h2 h1h3 h1h4 h1h5 h1h6 h1h7 h1h8 e1d1 e1f1 e1d2 e1e2 e1f2",
  ),
  (
    "Black castles either way",
    "r3k2r/8/8/8/8/8/8/4K3 b ha - 0 1",
    "a8a1 a8a2 a8a3 a8a4 a8a5 a8a6 a8a7 a8b8 a8c8 a8d8 h8h1 h8h2 h8h3 h8h4 h8h5 h8h6 h8h7 h8f8 h8g8 e8d7 e8e7 e8f7 e8d8 e8f8 e8h8 e8a8",
  ),
  (
    "A second rook on the landing square",
    "4k3/8/8/8/8/8/8/4KR1R w H - 0 1",
    "f1g1 f1f2 f1f3 f1f4 f1f5 f1f6 f1f7 f1f8 h1g1 h1h2 h1h3 h1h4 h1h5 h1h6 h1h7 h1h8 e1d1 e1d2 e1e2 e1f2",
  ),
  (
    "The inner rook holds the right",
    "4k3/8/8/8/8/8/8/4KR1R w F - 0 1",
    "f1g1 f1f2 f1f3 f1f4 f1f5 f1f6 f1f7 f1f8 h1g1 h1h2 h1h3 h1h4 h1h5 h1h6 h1h7 h1h8 e1d1 e1d2 e1e2 e1f2 e1f1",
  ),
  (
    "Lone kings",
    "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
    "e1d1 e1f1 e1d2 e1e2 e1f2",
  ),
  (
    "Pawn moves",
    "4k3/8/8/8/8/2p5/1P2P3/4K3 w - - 0 1",
    "b2b3 e2e3 b2b4 e2e4 b2c3 e1d1 e1f1 e1f2",
  ),
  (
    "Promotion by push and capture",
    "1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1",
    "a7b8q a7b8r a7b8b a7b8n a7a8q a7a8r a7a8b a7a8n e1d1 e1f1 e1d2 e1e2 e1f2",
  ),
  (
    "Pinned knight cannot move",
    "4k3/8/8/8/8/4r3/4N3/4K3 w - - 0 1",
    "e1f2 e1d2 e1f1 e1d1",
  ),
  (
    "Pinned rook moves along the pin",
    "4k3/8/8/8/4r3/8/4R3/4K3 w - - 0 1",
    "e1f2 e1d2 e1f1 e1d1 e2e4 e2e3",
  ),
  (
    "Check by knight: capture, or king moves",
    "4k3/8/8/8/8/3n4/4P3/4K3 w - - 0 1",
    "e2d3 e1d1 e1f1 e1d2",
  ),
  (
    "Double check: only the king moves",
    "4k3/8/8/8/1b6/3n4/4P3/4K3 w - - 0 1",
    "e1d1 e1f1",
  ),
  (
    "The rook shields the king, so castling long is not on",
    "4k3/8/8/8/8/8/8/qRK5 w B - 0 1",
    "b1a1 c1d2 c1c2 c1d1",
  ),
  (
    "Check with two answers",
    "Q1k1rqbb/1rp1p2p/2Np2p1/8/3PpP2/4P1P1/PPP4P/R2KR1B1 b EA - 4 14",
    "b7b8 c8d7",
  ),
  (
    "Check with one answer, a pawn's double step",
    "brkbn1rn/pppppp1p/7q/8/3PP1p1/6N1/PPP2PPP/BRKBNQR1 w GBgb - 2 4",
    "f2f4",
  ),
];

#[test]
fn the_legal_moves_are_the_ones_stockfish_lists() {
  for (what, fen, moves) in LEGAL {
    assert_eq!(
      legal(fen),
      sorted(moves.split_whitespace().map(str::to_owned)),
      "{what}: {fen}"
    );
  }
}

/// The ends of eight games, each a mate.
const MATES: [&str; 8] = [
  "5B2/p6p/5pp1/7k/4Np2/7Q/PP4PP/R4RK1 b - - 2 25",
  "8/8/6p1/3P2pk/8/4N3/P5PQ/4RK2 b - - 6 40",
  "8/1pp4p/6k1/p7/P4p2/8/7P/1N3q1K w - - 0 30",
  "2k5/p6p/1p4p1/2p5/P2q1B1P/1PKP2P1/4r3/8 w - - 3 32",
  "1rkb2r1/p1pppp2/8/1pP4p/7P/q2PP1P1/b1PB4/R1KB2R1 w Ggb - 5 21",
  "brkbn1rn/pppppp1p/7q/8/3PP3/5pN1/PPP3PP/BRKBNQR1 w GBgb - 0 5",
  "5r1k/p5r1/Qp4P1/2p4B/4P3/1P1PK2P/PRP2q2/8 w - - 9 28",
  "Q3krnq/p2ppppp/8/6P1/2pN4/2P1P3/P4PP1/B4KN1 b f - 2 15",
];

#[test]
fn a_mated_side_has_no_legal_move() {
  for fen in MATES {
    assert_eq!(legal(fen), Vec::<String>::new(), "{fen}");
  }
}

/// Positions in which a black pawn on d4 stands beside a white pawn that has just moved two
/// squares to e4, with how many legal moves Stockfish 19 counts and whether taking is one.
const BESIDE_A_DOUBLE_STEP: [(&str, &str, usize, bool); 4] = [
  (
    "Taking would leave the king to the rook along the rank",
    "8/8/8/8/k2pP2R/8/8/4K3 b - e3 0 1",
    6,
    false,
  ),
  (
    "The pawn is pinned down the file",
    "3k4/8/8/8/3pP3/8/8/3RK3 b - e3 0 1",
    6,
    false,
  ),
  (
    "The king is in check from a knight",
    "4k3/8/5N2/8/3pP3/8/8/4K3 b - e3 0 1",
    4,
    false,
  ),
  (
    "Taking removes the pawn that gives check",
    "8/8/8/5k2/3pP3/8/8/4K3 b - e3 0 1",
    9,
    true,
  ),
];

#[test]
fn a_pawn_is_taken_in_passing_only_when_that_is_legal() {
  for (what, fen, count, takes) in BESIDE_A_DOUBLE_STEP {
    let moves = legal(fen);
    assert_eq!(moves.len(), count, "{what}: {moves:?}");
    assert_eq!(moves.contains(&"d4e3".to_owned()), takes, "{what}");
  }
}

/// A position, a move, and the position after it, as Stockfish 19 writes it.
const STEPS: [(&str, &str, &str, &str); 29] = [
  (
    "Castle where only the rook moves",
    "4k3/8/8/8/8/8/8/6KR w H - 0 1",
    "g1h1",
    "4k3/8/8/8/8/8/8/5RK1 b - - 1 1",
  ),
  (
    "Castle where only the king moves",
    "4k3/8/8/8/8/8/8/3RK3 w D - 0 1",
    "e1d1",
    "4k3/8/8/8/8/8/8/2KR4 b - - 1 1",
  ),
  (
    "Castle where king and rook swap",
    "4k3/8/8/8/8/8/8/5KR1 w G - 0 1",
    "f1g1",
    "4k3/8/8/8/8/8/8/5RK1 b - - 1 1",
  ),
  (
    "Castle as in ordinary chess",
    "4k3/8/8/8/8/8/8/4K2R w H - 0 1",
    "e1h1",
    "4k3/8/8/8/8/8/8/5RK1 b - - 1 1",
  ),
  (
    "Quiet pawn double step, nobody to take",
    "rnqbbnkr/pppppppp/8/8/8/8/PPPPPPPP/RNQBBNKR w HAha - 0 1",
    "d2d4",
    "rnqbbnkr/pppppppp/8/8/3P4/8/PPP1PPPP/RNQBBNKR b HAha - 0 1",
  ),
  (
    "Knight move runs the clock",
    "rnqb1nkr/ppppp1pp/5pb1/8/3PP3/8/PPP2PPP/RNQBBNKR w HAha - 1 3",
    "f1g3",
    "rnqb1nkr/ppppp1pp/5pb1/8/3PP3/6N1/PPP2PPP/RNQBB1KR b HAha - 2 3",
  ),
  (
    "Black rook-only castle",
    "rnQb2kr/pp1pp1pp/5pb1/3p4/3PP3/6N1/PP3PPP/RN1BB1KR b HAha - 0 7",
    "g8h8",
    "rnQb1rk1/pp1pp1pp/5pb1/3p4/3PP3/6N1/PP3PPP/RN1BB1KR w HA - 1 8",
  ),
  (
    "White rook-only castle",
    "2r3k1/p5pp/4pp2/7Q/1B2p3/2N5/PP3PPP/R5KR w HA - 0 18",
    "g1h1",
    "2r3k1/p5pp/4pp2/7Q/1B2p3/2N5/PP3PPP/R4RK1 b - - 1 18",
  ),
  (
    "Rook taken at home before castling",
    "rb1qnk1r/pB2p1pp/1n1p1p2/1p6/2PP1P2/1P6/P3P1PP/R1NQNKBR w HAha - 1 9",
    "b7a8",
    "Bb1qnk1r/p3p1pp/1n1p1p2/1p6/2PP1P2/1P6/P3P1PP/R1NQNKBR b HAh - 0 9",
  ),
  (
    "Black king steps, rook takes its square",
    "nb1qnk1r/p3p1pp/3p1p2/1p1P4/2P2P2/1P6/P3P1PP/R1NQNKBR b HAh - 0 10",
    "f8h8",
    "nb1qnrk1/p3p1pp/3p1p2/1p1P4/2P2P2/1P6/P3P1PP/R1NQNKBR w HA - 1 11",
  ),
  (
    "White the same",
    "n2q1rk1/4p1p1/np1p1pP1/3P4/2P5/8/P3P1PP/R1NQ1K1R w HA - 0 18",
    "f1h1",
    "n2q1rk1/4p1p1/np1p1pP1/3P4/2P5/8/P3P1PP/R1NQ1RK1 b - - 1 18",
  ),
  (
    "Double step that can be taken",
    "n5k1/4p1p1/3p2P1/1p1P2pQ/2P5/8/P5P1/R1N2K2 b - - 0 26",
    "e7e5",
    "n5k1/6p1/3p2P1/1p1Pp1pQ/2P5/8/P5P1/R1N2K2 w - e6 0 27",
  ),
  (
    "Long castle, rook takes king square",
    "1r1kr1bb/1ppp3p/q3n1p1/p3Pp2/P4P2/2PNN1P1/4PB1P/QR1KR2B b EBeb - 2 10",
    "d8b8",
    "2krr1bb/1ppp3p/q3n1p1/p3Pp2/P4P2/2PNN1P1/4PB1P/QR1KR2B w EB - 3 11",
  ),
  (
    "King crosses the rook",
    "2krr1bb/1ppp3p/q3n1p1/p3Pp2/P4P2/2PNN1P1/4PB1P/QR1KR2B w EB - 3 11",
    "d1e1",
    "2krr1bb/1ppp3p/q3n1p1/p3Pp2/P4P2/2PNN1P1/4PB1P/QR3RKB b - - 4 11",
  ),
  (
    "King lands on the rook square",
    "q1r1k1br/pp1pp2p/4n1pQ/2p1b3/2P5/1P4P1/P2PPP1P/2RNKNBR b HChc - 0 6",
    "e8c8",
    "q1kr2br/pp1pp2p/4n1pQ/2p1b3/2P5/1P4P1/P2PPP1P/2RNKNBR w HC - 1 7",
  ),
  (
    "Rook taken at home with check",
    "2k1r3/p2p3p/1p4p1/2p5/2P5/1P2BqP1/P2P3P/2R1K2R b HC - 1 18",
    "f3h1",
    "2k1r3/p2p3p/1p4p1/2p5/2P5/1P2B1P1/P2P3P/2R1K2q w C - 0 19",
  ),
  (
    "Rook leaves home",
    "1rkb2r1/p1pppp1q/8/1pP4p/7P/2BP2P1/b1P1P2N/1RKB2R1 w GBgb - 0 14",
    "b1b2",
    "1rkb2r1/p1pppp1q/8/1pP4p/7P/2BP2P1/bRP1P2N/2KB2R1 b Ggb - 1 14",
  ),
  (
    "Rook comes home",
    "1rkb2r1/p1pppp2/4b3/1pP4p/q6P/3PP1P1/1RPB4/2KB2R1 w Ggb - 1 19",
    "b2b1",
    "1rkb2r1/p1pppp2/4b3/1pP4p/q6P/3PP1P1/2PB4/1RKB2R1 b Ggb - 2 19",
  ),
  (
    "Only move turns en passant on",
    "brkbn1rn/pppppp1p/7q/8/3PP1p1/6N1/PPP2PPP/BRKBNQR1 w GBgb - 2 4",
    "f2f4",
    "brkbn1rn/pppppp1p/7q/8/3PPPp1/6N1/PPP3PP/BRKBNQR1 b GBgb f3 0 4",
  ),
  (
    "En passant capture that mates",
    "brkbn1rn/pppppp1p/7q/8/3PPPp1/6N1/PPP3PP/BRKBNQR1 b GBgb f3 0 4",
    "g4f3",
    "brkbn1rn/pppppp1p/7q/8/3PP3/5pN1/PPP3PP/BRKBNQR1 w GBgb - 0 5",
  ),
  (
    "Rook moves off its square",
    "qr1bkrnn/p1pppppp/1p6/8/5PP1/5b2/PPPPP2P/QRBBKR1N w FBfb - 0 4",
    "f1f3",
    "qr1bkrnn/p1pppppp/1p6/8/5PP1/5R2/PPPPP2P/QRBBK2N b Bfb - 0 4",
  ),
  (
    "King-only castle",
    "qr2kr1n/p1bpp1pp/1p3p2/2p2P2/4N1P1/1P1P1P1P/P1P5/QRBBK3 b Bfb - 2 11",
    "e8f8",
    "qr3rkn/p1bpp1pp/1p3p2/2p2P2/4N1P1/1P1P1P1P/P1P5/QRBBK3 w B - 3 12",
  ),
  (
    "One capture costs both sides",
    "1r2kr1q/p2ppppp/5n2/6P1/2pN4/2P1PQ2/P4PP1/BR2KRN1 b FBfb - 0 12",
    "b8b1",
    "4kr1q/p2ppppp/5n2/6P1/2pN4/2P1PQ2/P4PP1/Br2KRN1 w Ff - 0 13",
  ),
  (
    "King move ends the last right",
    "4kr1q/p2ppppp/5n2/6P1/2pN4/2P1PQ2/P4PP1/Br2KRN1 w Ff - 0 13",
    "e1e2",
    "4kr1q/p2ppppp/5n2/6P1/2pN4/2P1PQ2/P3KPP1/Br3RN1 b f - 1 13",
  ),
  (
    "Promotion to a queen",
    "1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1",
    "a7a8q",
    "Qn2k3/8/8/8/8/8/8/4K3 b - - 0 1",
  ),
  (
    "Underpromotion that captures",
    "1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1",
    "a7b8n",
    "1N2k3/8/8/8/8/8/8/4K3 b - - 0 1",
  ),
  (
    "Black promotes to a rook",
    "4k3/8/8/8/8/8/p7/4K3 b - - 0 1",
    "a2a1r",
    "4k3/8/8/8/8/8/8/r3K3 w - - 0 2",
  ),
  (
    "Capture resets the clock",
    "4k3/8/8/8/8/3n4/4P3/4K3 w - - 7 20",
    "e2d3",
    "4k3/8/8/8/8/3P4/8/4K3 b - - 0 20",
  ),
  (
    "Black quiet move advances the move number",
    "4k3/8/8/8/8/8/8/4K2R b H - 3 9",
    "e8d7",
    "8/3k4/8/8/8/8/8/4K2R w H - 4 10",
  ),
];

#[test]
fn playing_a_move_gives_the_position_stockfish_gives() {
  for (what, before, text, after) in STEPS {
    assert_eq!(
      read(before)
        .play(mv(text))
        .map(|position| position.to_string()),
      Ok(after.to_owned()),
      "{what}: {text} in {before}"
    );
  }
}

#[test]
fn a_move_that_is_not_legal_is_refused_and_named() {
  let refused = |fen: &str, text: &str| {
    assert_eq!(
      read(fen).play(mv(text)),
      Err(IllegalMove(mv(text))),
      "{text} in {fen}"
    );
  };
  let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1";
  // A pawn does not move three squares, and a knight does not move like a rook.
  refused(start, "e2e5");
  refused(start, "b1b3");
  // The piece is the other side's, or there is none.
  refused(start, "e7e5");
  refused(start, "e3e4");
  // A rook does not jump its own pawn, and a king does not castle through its own pieces.
  refused(start, "a1a3");
  refused(start, "e1h1");
  // A pawn that reaches the last rank must become something, and one that does not cannot.
  refused("1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1", "a7a8");
  refused(start, "e2e4q");
  // Leaving the king in check.
  refused("4k3/8/8/8/8/4r3/4N3/4K3 w - - 0 1", "e2c3");
}
