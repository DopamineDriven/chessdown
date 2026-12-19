use proptest::prelude::*;

use super::*;
use crate::error::{IllegalMove, SanError};
use crate::moves::Move;
use crate::position::Position;
use crate::start::ScharnaglId;

fn read(fen: &str) -> Position {
  fen.parse().expect(fen)
}

fn mv(text: &str) -> Move {
  text.parse().expect(text)
}

fn sorted(items: impl IntoIterator<Item = String>) -> Vec<String> {
  let mut items: Vec<String> = items.into_iter().collect();
  items.sort();
  items
}

/// Positions of ordinary chess with every legal move as `chess.js` 1.4.0 writes it: the move,
/// a colon, and its notation. A castle is given as the king's square and then the rook's.
///
/// The last eight were set up to ask for one thing each: a rank digit, both a file and a rank,
/// a twin that is pinned and so asks for neither, mate, taking in passing, and promotion.
const BY_CHESS_JS: [(&str, &str); 14] = [
  (
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "d5d6:d6 d5e6:dxe6 e5c6:Nc6 e5d7:Nxd7 e5f7:Nxf7 e5g6:Nxg6 e5g4:Ng4 e5d3:Nd3 e5c4:Nc4 \
     c3a4:Na4 c3b5:Nb5 c3d1:Nd1 c3b1:Nb1 f3f4:Qf4 f3f5:Qf5 f3f6:Qxf6 f3g4:Qg4 f3h5:Qh5 \
     f3g3:Qg3 f3h3:Qxh3 f3e3:Qe3 f3d3:Qd3 a2a3:a3 a2a4:a4 b2b3:b3 d2e3:Be3 d2f4:Bf4 d2g5:Bg5 \
     d2h6:Bh6 d2c1:Bc1 e2d3:Bd3 e2c4:Bc4 e2b5:Bb5 e2a6:Bxa6 e2f1:Bf1 e2d1:Bd1 g2g3:g3 \
     g2g4:g4 g2h3:gxh3 a1b1:Rb1 a1c1:Rc1 a1d1:Rd1 e1f1:Kf1 e1d1:Kd1 h1g1:Rg1 h1f1:Rf1 \
     e1h1:O-O e1a1:O-O-O",
  ),
  (
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "d7c8n:dxc8=N d7c8b:dxc8=B d7c8r:dxc8=R d7c8q:dxc8=Q c4b5:Bb5 c4a6:Ba6 c4d5:Bd5 c4e6:Be6 \
     c4f7:Bxf7 c4d3:Bd3 c4b3:Bb3 a2a3:a3 a2a4:a4 b2b3:b3 b2b4:b4 c2c3:c3 e2c3:Nec3 e2d4:Nd4 \
     e2f4:Nf4 e2g3:Ng3 e2g1:Ng1 g2g3:g3 g2g4:g4 h2h3:h3 h2h4:h4 b1a3:Na3 b1c3:Nbc3 b1d2:Nd2 \
     c1d2:Bd2 c1e3:Be3 c1f4:Bf4 c1g5:Bg5 c1h6:Bh6 d1d2:Qd2 d1d3:Qd3 d1d4:Qd4 d1d5:Qd5 \
     d1d6:Qd6 e1d2:Kd2 e1f2:Kxf2 e1f1:Kf1 h1g1:Rg1 h1f1:Rf1 e1h1:O-O",
  ),
  (
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    "g5f6:Bxf6 g5h6:Bh6 g5h4:Bh4 g5f4:Bf4 g5e3:Be3 g5d2:Bd2 g5c1:Bc1 c4b5:Bb5 c4a6:Bxa6 \
     c4d5:Bd5 c4e6:Be6 c4f7:Bxf7+ c4b3:Bb3 c4a2:Ba2 a3a4:a4 c3a4:Na4 c3b5:Nb5 c3d5:Nd5 \
     c3d1:Nd1 c3b1:Nb1 c3a2:Na2 d3d4:d4 f3d4:Nd4 f3e5:Nxe5 f3h4:Nh4 f3e1:Ne1 f3d2:Nd2 \
     b2b3:b3 b2b4:b4 e2e3:Qe3 e2e1:Qe1 e2d1:Qd1 e2d2:Qd2 g2g3:g3 h2h3:h3 h2h4:h4 a1a2:Ra2 \
     a1b1:Rab1 a1c1:Rac1 a1d1:Rad1 a1e1:Rae1 f1e1:Rfe1 f1d1:Rfd1 f1c1:Rfc1 f1b1:Rfb1 \
     g1h1:Kh1",
  ),
  (
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "a5a6:Ka6 a5a4:Ka4 b4c4:Rc4 b4d4:Rd4 b4e4:Re4 b4f4:Rxf4+ b4b3:Rb3 b4b2:Rb2 b4b1:Rb1 \
     b4a4:Ra4 e2e3:e3 e2e4:e4 g2g3:g3+ g2g4:g4",
  ),
  (
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "b4c5:Bc5 c4c5:c5 f3d4:Nd4 d2d4:d4 f1f2:Rf2 g1h1:Kh1",
  ),
  (
    "r3k2r/pppqbppp/2n1bn2/3pp3/3PP3/2N1BN2/PPPQBPPP/R3K2R b KQkq - 0 1",
    "a8b8:Rb8 a8c8:Rc8 a8d8:Rd8 e8f8:Kf8 e8d8:Kd8 h8g8:Rg8 h8f8:Rf8 a7a6:a6 a7a5:a5 b7b6:b6 \
     b7b5:b5 d7c8:Qc8 d7d8:Qd8 d7d6:Qd6 e7d8:Bd8 e7f8:Bf8 e7d6:Bd6 e7c5:Bc5 e7b4:Bb4 \
     e7a3:Ba3 g7g6:g6 g7g5:g5 h7h6:h6 h7h5:h5 c6b8:Nb8 c6d8:Nd8 c6d4:Nxd4 c6b4:Nb4 c6a5:Na5 \
     e6f5:Bf5 e6g4:Bg4 e6h3:Bh3 f6g8:Ng8 f6h5:Nh5 f6g4:Ng4 f6e4:Nxe4 d5e4:dxe4 e5d4:exd4 \
     e8h8:O-O e8a8:O-O-O",
  ),
  (
    "1k6/8/8/8/Q6Q/8/8/Q3K3 w - - 0 1",
    "a4a5:Qa5 a4a6:Qa6 a4a7:Qa7+ a4a8:Qa8+ a4b5:Qb5+ a4c6:Qc6 a4d7:Qd7 a4e8:Qe8+ a4b4:Qab4+ \
     a4c4:Qac4 a4d4:Qa4d4 a4e4:Qae4 a4f4:Qaf4+ a4g4:Qag4 a4b3:Qb3+ a4c2:Qc2 a4d1:Q4d1 \
     a4a3:Q4a3 a4a2:Q4a2 h4g5:Qg5 h4f6:Qhf6 h4e7:Qe7 h4d8:Qd8+ h4h5:Qh5 h4h6:Qh6 h4h7:Qh7 \
     h4h8:Qhh8+ h4h3:Qh3 h4h2:Qh2+ h4h1:Qh1 h4g3:Qg3+ h4f2:Qf2 h4g4:Qhg4 h4f4:Qhf4+ \
     h4e4:Qhe4 h4d4:Qhd4 h4c4:Qhc4 h4b4:Qhb4+ a1a2:Q1a2 a1a3:Q1a3 a1b2:Qb2+ a1c3:Qc3 \
     a1d4:Q1d4 a1e5:Qe5+ a1f6:Qaf6 a1g7:Qg7 a1h8:Qah8+ a1b1:Qb1+ a1c1:Qc1 a1d1:Q1d1 e1d2:Kd2 \
     e1e2:Ke2 e1f2:Kf2 e1f1:Kf1 e1d1:Kd1",
  ),
  (
    "4k3/8/8/2N3N1/8/2N3N1/8/4K3 w - - 0 1",
    "c5a6:Na6 c5b7:Nb7 c5d7:Nd7 c5e6:Nce6 c5e4:Nc5e4 c5d3:Nd3 c5b3:Nb3 c5a4:N5a4 g5e6:Nge6 \
     g5f7:Nf7 g5h7:Nh7 g5h3:Nh3 g5f3:Nf3 g5e4:Ng5e4 c3a4:N3a4 c3b5:Nb5 c3d5:Nd5 c3e4:Nc3e4 \
     c3e2:Nce2 c3d1:Nd1 c3b1:Nb1 c3a2:Na2 g3e4:Ng3e4 g3f5:Nf5 g3h5:Nh5 g3h1:Nh1 g3f1:Nf1 \
     g3e2:Nge2 e1d2:Kd2 e1e2:Ke2 e1f2:Kf2 e1f1:Kf1 e1d1:Kd1",
  ),
  (
    "4k3/1b6/8/8/8/8/2N3N1/7K w - - 0 1",
    "c2a3:Na3 c2b4:Nb4 c2d4:Nd4 c2e3:Ne3 c2e1:Ne1 c2a1:Na1 h1h2:Kh2 h1g1:Kg1",
  ),
  (
    "6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1",
    "a1a2:Ra2 a1a3:Ra3 a1a4:Ra4 a1a5:Ra5 a1a6:Ra6 a1a7:Ra7 a1a8:Ra8# a1b1:Rb1 a1c1:Rc1 \
     a1d1:Rd1 e1d2:Kd2 e1e2:Ke2 e1f2:Kf2 e1f1:Kf1 e1d1:Kd1",
  ),
  (
    "rnbqkbnr/ppp1pppp/8/8/3pP3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 3",
    "b8d7:Nd7 b8c6:Nc6 b8a6:Na6 c8d7:Bd7 c8e6:Be6 c8f5:Bf5 c8g4:Bg4 c8h3:Bh3 d8d7:Qd7 \
     d8d6:Qd6 d8d5:Qd5 e8d7:Kd7 g8h6:Nh6 g8f6:Nf6 a7a6:a6 a7a5:a5 b7b6:b6 b7b5:b5 c7c6:c6 \
     c7c5:c5 e7e6:e6 e7e5:e5 f7f6:f6 f7f5:f5 g7g6:g6 g7g5:g5 h7h6:h6 h7h5:h5 d4d3:d3 \
     d4e3:dxe3",
  ),
  (
    "8/P6k/8/8/8/8/8/K7 w - - 0 1",
    "a7a8n:a8=N a7a8b:a8=B a7a8r:a8=R a7a8q:a8=Q a1a2:Ka2 a1b2:Kb2 a1b1:Kb1",
  ),
  (
    "4k3/8/8/8/8/8/p7/4K2R b - - 0 1",
    "e8f8:Kf8 e8f7:Kf7 e8e7:Ke7 e8d7:Kd7 e8d8:Kd8 a2a1n:a1=N a2a1b:a1=B a2a1r:a1=R+ \
     a2a1q:a1=Q+",
  ),
  (
    "R6R/8/8/8/8/8/8/R2K2k1 w - - 0 1",
    "a8b8:Rab8 a8c8:Rac8 a8d8:Rad8 a8e8:Rae8 a8f8:Raf8 a8g8:Rag8+ a8a7:R8a7 a8a6:R8a6 \
     a8a5:R8a5 a8a4:R8a4 a8a3:R8a3 a8a2:R8a2 h8h7:Rh7 h8h6:Rh6 h8h5:Rh5 h8h4:Rh4 h8h3:Rh3 \
     h8h2:Rh2 h8h1:Rh1+ h8g8:Rhg8+ h8f8:Rhf8 h8e8:Rhe8 h8d8:Rhd8 h8c8:Rhc8 h8b8:Rhb8 \
     a1a2:R1a2 a1a3:R1a3 a1a4:R1a4 a1a5:R1a5 a1a6:R1a6 a1a7:R1a7 a1b1:Rb1 a1c1:Rc1 d1c2:Kc2+ \
     d1d2:Kd2+ d1e2:Ke2+ d1e1:Ke1 d1c1:Kc1",
  ),
];

#[test]
fn every_legal_move_is_written_as_chess_js_writes_it() {
  for (fen, moves) in BY_CHESS_JS {
    let position = read(fen);
    let legal = position.legal_moves();
    let written = legal.iter().map(|mv| {
      let san = position.san(*mv).expect("a legal move has a notation");
      format!("{mv}:{san}")
    });
    assert_eq!(
      sorted(written),
      sorted(moves.split_whitespace().map(str::to_owned)),
      "{fen}"
    );
  }
}

/// A position, a move, and the move as chess.com wrote it in a game of Chess960. Castles of
/// every shape, moves that need a file letter or a rank digit, checks and mates.
const BY_CHESS_COM: [(&str, &str, &str); 31] = [
  (
    "rnqb2kr/pp1pp1pp/2p2pb1/3P4/3PP3/6N1/PP3PPP/RNQBB1KR b HAha - 0 6",
    "c6d5",
    "cxd5",
  ),
  (
    "rnQb2kr/pp1pp1pp/5pb1/3p4/3PP3/6N1/PP3PPP/RN1BB1KR b HAha - 0 7",
    "g8h8",
    "O-O",
  ),
  (
    "2r3k1/p5pp/4pp2/7Q/1B2p3/2N5/PP3PPP/R5KR w HA - 0 18",
    "g1h1",
    "O-O",
  ),
  (
    "2Q2B2/p6p/5pp1/7k/4Np2/8/PP4PP/R4RK1 w - - 1 25",
    "c8h3",
    "Qh3#",
  ),
  (
    "nb1qnk1r/p3p1pp/3p1p2/1p1P4/2P2P2/1P6/P3P1PP/R1NQNKBR b HAh - 0 10",
    "f8h8",
    "O-O",
  ),
  (
    "nb1qnrk1/p3p1pp/3p1p2/3P4/2P2P2/5N2/P3P1PP/R1NQ1KBR b HA - 0 12",
    "e8c7",
    "Nec7",
  ),
  (
    "n2q1rk1/4p1p1/np1p1pP1/3P4/2P5/8/P3P1PP/R1NQ1K1R w HA - 0 18",
    "f1h1",
    "O-O",
  ),
  (
    "n4rk1/4p1p1/3p1pP1/1p1P2PQ/2P5/8/P4KP1/R1N5 b - - 0 24",
    "f6g5",
    "fxg5+",
  ),
  ("8/8/6p1/3PQ1pk/8/4N3/P5P1/4RK2 w - - 5 40", "e5h2", "Qh2#"),
  (
    "qr1krnbb/1ppp3p/3n2p1/p3pp2/3P1P2/2P1N1P1/PP2P2P/QRNKR1BB w EBeb - 0 6",
    "d4e5",
    "dxe5",
  ),
  (
    "qr1kr1bb/1ppp3p/4n1p1/p3Pp2/P3nP2/2PNN1P1/1P2P2P/QR1KR1BB b EBeb - 2 8",
    "e4c3",
    "Nxc3+",
  ),
  (
    "1r1kr1bb/1ppp3p/q3n1p1/p3Pp2/P4P2/2PNN1P1/4PB1P/QR1KR2B b EBeb - 2 10",
    "d8b8",
    "O-O-O",
  ),
  (
    "2krr1bb/1ppp3p/q3n1p1/p3Pp2/P4P2/2PNN1P1/4PB1P/QR1KR2B w EB - 3 11",
    "d1e1",
    "O-O",
  ),
  (
    "2kr2bb/1pp4p/q7/p3pp2/P4P2/2P1N3/4P1BP/QR3RK1 w - - 0 17",
    "b1d1",
    "Rbd1",
  ),
  (
    "8/1pp4p/6k1/p7/P4p2/8/7P/1N2qB1K b - - 2 29",
    "e1f1",
    "Qxf1#",
  ),
  (
    "1rqbbkrn/pp2pppp/1n1p4/2pP4/4P3/7P/PPP2PP1/NRQBBKRN b GBgb - 0 4",
    "e8b5",
    "Bb5+",
  ),
  (
    "q1r1k1br/pp1pp2p/4n1pQ/2p1b3/2P5/1P4P1/P2PPP1P/2RNKNBR b HChc - 0 6",
    "e8c8",
    "O-O-O",
  ),
  (
    "q1kr2br/pp1pp2p/4n1pQ/2p1b3/2P5/1P4P1/P2PPP1P/2RNKNBR w HC - 1 7",
    "f1e3",
    "Nfe3",
  ),
  (
    "q1kr3r/p2ppb1p/1p1bn1pQ/2pN4/2P5/1P3PP1/P2PP2P/2RNK1BR w HC - 0 10",
    "d1c3",
    "N1c3",
  ),
  (
    "q1kr3r/p2pp1Qp/1p1b2p1/2pN4/2P5/1P3PP1/P2P3P/2R1K1BR b HC - 0 13",
    "h8f8",
    "Rhf8",
  ),
  (
    "2kr1r2/p2p3p/1p4p1/2p5/2P5/1P2QqP1/P2P3P/2R1K1BR b HC - 1 16",
    "d8e8",
    "Rde8",
  ),
  (
    "2k1Qr2/p2p3p/1p4p1/2p5/2P5/1P3qP1/P2P3P/2R1K1BR b HC - 0 17",
    "f8e8",
    "Rxe8+",
  ),
  (
    "2k5/p6p/1p4p1/2pq4/P4B1P/1PKP2P1/4r3/8 b - - 2 31",
    "d5d4",
    "Qd4#",
  ),
  (
    "1rkb2r1/p1pppp2/8/1pP4p/q6P/3PP1P1/b1PB4/R1KB2R1 b Ggb - 4 20",
    "a4a3",
    "Qa3#",
  ),
  (
    "brkbn1rn/pppppp1p/7q/8/3PPPp1/6N1/PPP3PP/BRKBNQR1 b GBgb f3 0 4",
    "g4f3",
    "gxf3#",
  ),
  (
    "qr2kr1n/p1bpp1pp/1p3p2/2p2P2/4N1P1/1P1P1P1P/P1P5/QRBBK3 b Bfb - 2 11",
    "e8f8",
    "O-O",
  ),
  (
    "qr3rk1/p2p1npp/1p2Pp2/2p1b3/2Q1N1P1/1P1P1P1P/P1P5/1RBBK3 w B - 1 15",
    "e6f7",
    "exf7+",
  ),
  (
    "5r1k/p5r1/Qp4P1/2p4B/4P3/1P1PK2P/PRP4q/8 b - - 8 27",
    "h2f2",
    "Qf2#",
  ),
  (
    "1r1bkr1q/p1pppppp/3n1n2/1p6/7P/4PQ2/PPPP1PP1/BRN1KRN1 b FBfb - 0 5",
    "d6e4",
    "Nde4",
  ),
  (
    "1r2kr1q/p2ppppp/5n2/b5P1/2pN4/2P1PQ2/PP3PP1/BR2KRN1 b FBfb - 0 11",
    "a5c3",
    "Bxc3+",
  ),
  (
    "4krnq/p2ppppp/8/6P1/2pN4/2P1PQ2/P4PP1/B4KN1 w f - 1 15",
    "f3a8",
    "Qa8#",
  ),
];

#[test]
fn a_chess960_move_is_written_as_chess_com_wrote_it() {
  for (fen, uci, san) in BY_CHESS_COM {
    assert_eq!(read(fen).san(mv(uci)), Ok(san.to_owned()), "{uci} in {fen}");
  }
}

#[test]
fn what_was_written_reads_back_as_the_move() {
  for (fen, uci, san) in BY_CHESS_COM {
    assert_eq!(read(fen).parse_san(san), Ok(mv(uci)), "{san} in {fen}");
  }
  for (fen, moves) in BY_CHESS_JS {
    let position = read(fen);
    for pair in moves.split_whitespace() {
      let (uci, san) = pair
        .split_once(':')
        .expect("a move, a colon and its notation");
      assert_eq!(position.parse_san(san), Ok(mv(uci)), "{san} in {fen}");
    }
  }
}

#[test]
fn a_move_that_is_not_legal_has_no_notation() {
  let start = read("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1");
  assert_eq!(start.san(mv("e2e5")), Err(IllegalMove(mv("e2e5"))));
  assert_eq!(start.san(mv("e1h1")), Err(IllegalMove(mv("e1h1"))));
}

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1";

/// Four knights that can all reach e4.
const FOUR_KNIGHTS: &str = "4k3/8/8/2N3N1/8/2N3N1/8/4K3 w - - 0 1";

#[test]
fn a_move_may_be_written_more_fully_than_it_needs() {
  let start = read(START);
  // Only one knight reaches f3, so `Nf3` is enough. Naming its file or its square is no error.
  for text in ["Nf3", "Ngf3", "N1f3", "Ng1f3"] {
    assert_eq!(start.parse_san(text), Ok(mv("g1f3")), "{text}");
  }
  let knights = read(FOUR_KNIGHTS);
  assert_eq!(knights.parse_san("Nc5e4"), Ok(mv("c5e4")));
}

#[test]
fn the_mark_for_a_capture_is_not_what_decides_the_move() {
  // A pawn on e4 that can take on d5.
  let position = read("rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w HAha - 0 2");
  for text in ["exd5", "ed5"] {
    assert_eq!(position.parse_san(text), Ok(mv("e4d5")), "{text}");
  }
  // A knight move that takes nothing, written as if it did.
  assert_eq!(position.parse_san("Nxf3"), Ok(mv("g1f3")));
}

#[test]
fn marks_after_a_move_are_set_aside() {
  let position = read("2Q2B2/p6p/5pp1/7k/4Np2/8/PP4PP/R4RK1 w - - 1 25");
  for text in ["Qh3#", "Qh3+", "Qh3", "Qh3!", "Qh3??", "Qh3#!?", "Qh3+!!"] {
    assert_eq!(position.parse_san(text), Ok(mv("c8h3")), "{text}");
  }
}

#[test]
fn a_castle_may_be_written_with_zeros() {
  let position = read("r3k2r/8/8/8/8/8/8/R3K2R w HAha - 0 1");
  assert_eq!(position.parse_san("O-O"), Ok(mv("e1h1")));
  assert_eq!(position.parse_san("0-0"), Ok(mv("e1h1")));
  assert_eq!(position.parse_san("O-O-O"), Ok(mv("e1a1")));
  assert_eq!(position.parse_san("0-0-0"), Ok(mv("e1a1")));
  assert_eq!(position.parse_san("O-O+"), Ok(mv("e1h1")));
}

#[test]
fn a_promotion_may_be_written_without_its_equals_sign() {
  let position = read("1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1");
  assert_eq!(position.parse_san("a8=Q"), Ok(mv("a7a8q")));
  assert_eq!(position.parse_san("a8Q"), Ok(mv("a7a8q")));
  assert_eq!(position.parse_san("axb8=N"), Ok(mv("a7b8n")));
  // A pawn that reaches the last rank has to become something.
  assert_eq!(
    position.parse_san("a8"),
    Err(SanError::Illegal("a8".to_owned()))
  );
}

#[test]
fn a_move_that_more_than_one_piece_could_make_is_refused() {
  let ambiguous = |fen: &str, text: &str| {
    assert_eq!(
      read(fen).parse_san(text),
      Err(SanError::Ambiguous(text.to_owned())),
      "{text} in {fen}"
    );
  };
  ambiguous(FOUR_KNIGHTS, "Ne4");
  // A file leaves two knights, and so does a rank.
  ambiguous(FOUR_KNIGHTS, "Nce4");
  ambiguous(FOUR_KNIGHTS, "N5e4");
}

#[test]
fn a_move_that_no_piece_can_make_is_refused() {
  for text in ["Ke2", "Nf4", "O-O", "O-O-O", "exd5", "e5", "Qd4", "Nbf3"] {
    assert_eq!(
      read(START).parse_san(text),
      Err(SanError::Illegal(text.to_owned())),
      "{text}"
    );
  }
}

#[test]
fn text_that_is_no_notation_is_refused() {
  for text in [
    "", "x", "e9", "i4", "Nz3", "O-O-O-O", "O", "nf3", "e4e5e6", "=Q", "+", "Ne", "N3", "e4=K",
    "Pe4", "e2-e4",
  ] {
    assert_eq!(
      read(START).parse_san(text),
      Err(SanError::Unreadable(text.to_owned())),
      "{text:?}"
    );
  }
}

/// Positions Stockfish 19 says are check, and positions it says are not.
#[test]
fn a_position_knows_whether_its_side_to_move_is_in_check() {
  for fen in [
    "brkbn1rn/pppppp1p/7q/8/3PP1p1/6N1/PPP2PPP/BRKBNQR1 w GBgb - 2 4",
    "1rqb1krn/pp2pppp/1n1p4/1bpP4/4P3/7P/PPP2PP1/NRQBBKRN w GBgb - 1 5",
    "Q1k1rqbb/1rp1p2p/2Np2p1/8/3PpP2/4P1P1/PPP4P/R2KR1B1 b EA - 4 14",
    "5B2/p6p/5pp1/7k/4Np2/7Q/PP4PP/R4RK1 b - - 2 25",
    "2k1r3/p2p3p/1p4p1/2p5/2P5/1P2B1P1/P2P3P/2R1K2q w C - 0 19",
  ] {
    assert!(read(fen).is_check(), "{fen}");
  }
  for fen in [
    START,
    "brkbn1rn/pppppp1p/7q/8/3PPPp1/6N1/PPP3PP/BRKBNQR1 b GBgb f3 0 4",
    "1rqb1krn/pp4pp/3pp3/4n3/1Pp1P3/7P/P3BPP1/NR2BKRN w GBgb - 0 11",
    "4k3/8/8/8/8/8/8/qRK5 w B - 0 1",
  ] {
    assert!(!read(fen).is_check(), "{fen}");
  }
}

proptest! {
  #![proptest_config(ProptestConfig::with_cases(96))]

  /// In every position of a random game, each legal move has a notation of its own, and that
  /// notation reads back as the move.
  #[test]
  fn in_a_random_game_every_notation_reads_back_as_its_move(
    number in 0..960_u16,
    picks in prop::collection::vec(any::<prop::sample::Index>(), 0..80),
  ) {
    let id = ScharnaglId::try_from(number).expect("a number from 0 to 959");
    let mut position = Position::start(id);
    for pick in picks {
      let legals = position.legals();
      if legals.is_empty() {
        break;
      }
      let mut seen = std::collections::HashSet::new();
      for legal in &legals {
        let san = write(&legals, legal);
        prop_assert_eq!(parse(&legals, &san), Ok(legal.mv), "{} in {}", san, position);
        prop_assert!(seen.insert(san.clone()), "{} twice in {}", san, position);
      }
      position = pick.get(&legals).after;
    }
  }
}

#[test]
fn a_bare_square_is_a_pawn_moving_along_its_own_file() {
  // The pawn on e4 can take on d5, and no pawn can step there. `d5` alone is not that capture.
  let position = read("rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w HAha - 0 2");
  assert_eq!(
    position.parse_san("d5"),
    Err(SanError::Illegal("d5".to_owned()))
  );
  assert_eq!(position.parse_san("d4"), Ok(mv("d2d4")));
}
