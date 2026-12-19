use super::*;
use crate::position::Position;

fn read(fen: &str) -> Position {
  fen.parse().expect(fen)
}

/// Positions with the number of sequences of legal moves Stockfish 19 counts from each, at one
/// move deep, then two, and so on. The first six are the positions engine writers check their
/// move generation with. The rest are Chess960: three starts, and four middle games in which a
/// king stands beside a rook it may castle with.
const COUNTS: [(&str, &str, &[u64]); 13] = [
  (
    "Ordinary start",
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1",
    &[20, 400, 8_902, 197_281, 4_865_609],
  ),
  (
    "Kiwipete",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    &[48, 2_039, 97_862, 4_085_603],
  ),
  (
    "Endgame with pins and en passant",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    &[14, 191, 2_812, 43_238, 674_624],
  ),
  (
    "Promotions and checks",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    &[6, 264, 9_467, 422_333],
  ),
  (
    "A promotion that captures into check",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    &[44, 1_486, 62_379, 2_103_487],
  ),
  (
    "Quiet middle game",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    &[46, 2_079, 89_890, 3_894_594],
  ),
  (
    "Start 0",
    "bbqnnrkr/pppppppp/8/8/8/8/PPPPPPPP/BBQNNRKR w HFhf - 0 1",
    &[20, 400, 9_006, 201_143],
  ),
  (
    "Start 959",
    "rkrnnqbb/pppppppp/8/8/8/8/PPPPPPPP/RKRNNQBB w CAca - 0 1",
    &[20, 400, 9_006, 201_143],
  ),
  (
    "Start 425",
    "rnqbbnkr/pppppppp/8/8/8/8/PPPPPPPP/RNQBBNKR w HAha - 0 1",
    &[20, 400, 9_044, 204_016],
  ),
  (
    "Both sides about to castle, rooks beside kings",
    "1r1kr1bb/1ppp3p/q3n1p1/p3Pp2/P4P2/2PNN1P1/4PB1P/QR1KR2B b EBeb - 2 10",
    &[34, 1_294, 45_523, 1_766_527],
  ),
  (
    "King may land on its rook's square",
    "q1r1k1br/pp1pp2p/4n1pQ/2p1b3/2P5/1P4P1/P2PPP1P/2RNKNBR b HChc - 0 6",
    &[34, 1_013, 31_035, 934_775],
  ),
  (
    "King-only castle on offer",
    "qr2kr1n/p1bpp1pp/1p3p2/2p2P2/4N1P1/1P1P1P1P/P1P5/QRBBK3 b Bfb - 2 11",
    &[33, 1_096, 34_257, 1_105_924],
  ),
  (
    "King on c1 with both rights",
    "1rkb2r1/p1pppp1q/8/1pP4p/7P/2BP2P1/b1P1P2N/1RKB2R1 w GBgb - 0 14",
    &[30, 1_006, 28_175, 968_680],
  ),
];

/// A count this size or smaller is checked in every run of the tests. Larger ones take long
/// without optimization and are left to `the_deep_counts_are_what_stockfish_counts`.
const QUICK: u64 = 50_000;

#[test]
fn no_moves_deep_there_is_the_one_sequence_of_no_moves() {
  for (_, fen, _) in COUNTS {
    assert_eq!(perft(&read(fen), 0), 1);
  }
}

#[test]
fn the_sequences_of_legal_moves_number_what_stockfish_counts() {
  for (what, fen, counts) in COUNTS {
    let position = read(fen);
    for (depth, &count) in (1..).zip(counts).take_while(|(_, count)| **count <= QUICK) {
      assert_eq!(
        perft(&position, depth),
        count,
        "{what}, {depth} deep: {fen}"
      );
    }
  }
}

/// Run with `cargo test --release -- --ignored`.
#[test]
#[ignore = "counts millions of positions, which wants an optimized build"]
fn the_deep_counts_are_what_stockfish_counts() {
  for (what, fen, counts) in COUNTS {
    let position = read(fen);
    for (depth, &count) in (1..).zip(counts).skip_while(|(_, count)| **count <= QUICK) {
      assert_eq!(
        perft(&position, depth),
        count,
        "{what}, {depth} deep: {fen}"
      );
    }
  }
}
