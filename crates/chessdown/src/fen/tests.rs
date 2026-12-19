use crate::castling::Wing;
use crate::error::{FenError, PositionError};
use crate::piece::{Color, Piece, Role};
use crate::position::Position;
use crate::square::File;
use crate::testing::at;

fn read(fen: &str) -> Position {
  fen.parse().expect(fen)
}

/// Positions as Stockfish 19 wrote them with `UCI_Chess960` on, in which nobody can castle and
/// no pawn can be taken in passing.
const PLAIN: [&str; 7] = [
  "4k3/8/8/8/8/8/8/5RK1 b - - 1 1",
  "4k3/8/8/8/8/8/8/2KR4 b - - 1 1",
  "5B2/p6p/5pp1/7k/4Np2/7Q/PP4PP/R4RK1 b - - 2 25",
  "8/8/6p1/3P2pk/8/4N3/P5PQ/4RK2 b - - 6 40",
  "8/1pp4p/6k1/p7/P4p2/8/7P/1N3q1K w - - 0 30",
  "2k5/p6p/1p4p1/2p5/P2q1B1P/1PKP2P1/4r3/8 w - - 3 32",
  "5r1k/p5r1/Qp4P1/2p4B/4P3/1P1PK2P/PRP2q2/8 w - - 9 28",
];

#[test]
fn each_field_of_a_fen_is_read_into_the_position() {
  let position = read("5B2/p6p/5pp1/7k/4Np2/7Q/PP4PP/R4RK1 b - - 2 25");
  let piece = |color, role| Some(Piece { color, role });

  assert_eq!(
    position.piece_at(at("f8")),
    piece(Color::White, Role::Bishop)
  );
  assert_eq!(position.piece_at(at("a7")), piece(Color::Black, Role::Pawn));
  assert_eq!(position.piece_at(at("h5")), piece(Color::Black, Role::King));
  assert_eq!(
    position.piece_at(at("e4")),
    piece(Color::White, Role::Knight)
  );
  assert_eq!(position.piece_at(at("f4")), piece(Color::Black, Role::Pawn));
  assert_eq!(
    position.piece_at(at("h3")),
    piece(Color::White, Role::Queen)
  );
  assert_eq!(position.piece_at(at("a1")), piece(Color::White, Role::Rook));
  assert_eq!(position.piece_at(at("g1")), piece(Color::White, Role::King));
  assert_eq!(position.piece_at(at("e5")), None);
  assert_eq!(position.piece_at(at("h1")), None);

  assert_eq!(position.turn(), Color::Black);
  assert_eq!(position.en_passant(), None);
  assert_eq!(position.halfmove_clock(), 2);
  assert_eq!(position.fullmove_number(), 25);
}

#[test]
fn a_position_is_written_as_the_fen_it_was_read_from() {
  for fen in PLAIN {
    assert_eq!(read(fen).to_string(), fen);
  }
}

#[test]
fn the_space_between_fields_may_be_any_width() {
  assert_eq!(
    read("  4k3/8/8/8/8/8/8/5RK1   b\t-  - 1   1 "),
    read("4k3/8/8/8/8/8/8/5RK1 b - - 1 1")
  );
}

/// Positions as Stockfish 19 wrote them with `UCI_Chess960` on, in which somebody may still
/// castle. It writes each right as the file of its rook.
const WITH_RIGHTS: [&str; 17] = [
  "4k3/8/8/8/8/8/8/6KR w H - 0 1",
  "4k3/8/8/8/8/8/8/3RK3 w D - 0 1",
  "4k3/8/8/8/8/8/8/5KR1 w G - 0 1",
  "4k3/8/8/8/8/8/8/4K2R w H - 0 1",
  "4k3/8/8/8/8/8/8/qRK5 w B - 0 1",
  "1r1kr1bb/1ppp3p/q3n1p1/p3Pp2/P4P2/2PNN1P1/4PB1P/QR1KR2B b EBeb - 2 10",
  "2krr1bb/1ppp3p/q3n1p1/p3Pp2/P4P2/2PNN1P1/4PB1P/QR1KR2B w EB - 3 11",
  "q1r1k1br/pp1pp2p/4n1pQ/2p1b3/2P5/1P4P1/P2PPP1P/2RNKNBR b HChc - 0 6",
  "qr2kr1n/p1bpp1pp/1p3p2/2p2P2/4N1P1/1P1P1P1P/P1P5/QRBBK3 b Bfb - 2 11",
  "Bb1qnk1r/p3p1pp/1n1p1p2/1p6/2PP1P2/1P6/P3P1PP/R1NQNKBR b HAh - 0 9",
  "2k1r3/p2p3p/1p4p1/2p5/2P5/1P2B1P1/P2P3P/2R1K2q w C - 0 19",
  "4kr1q/p2ppppp/5n2/6P1/2pN4/2P1PQ2/P4PP1/Br2KRN1 w Ff - 0 13",
  "1rkb2r1/p1pppp2/4b3/1pP4p/q6P/3PP1P1/2PB4/1RKB2R1 b Ggb - 2 19",
  "1rqb1krn/pp2pppp/1n1p4/1bpP4/4P3/7P/PPP2PP1/NRQBBKRN w GBgb - 1 5",
  "Q1k1rqbb/1rp1p2p/2Np2p1/8/3PpP2/4P1P1/PPP4P/R2KR1B1 b EA - 4 14",
  "1rkb2r1/p1pppp2/8/1pP4p/7P/q2PP1P1/b1PB4/R1KB2R1 w Ggb - 5 21",
  "Q3krnq/p2ppppp/8/6P1/2pN4/2P1P3/P4PP1/B4KN1 b f - 2 15",
];

#[test]
fn rights_are_written_as_the_file_of_each_rook() {
  for fen in WITH_RIGHTS {
    assert_eq!(read(fen).to_string(), fen);
  }
}

#[test]
fn a_right_is_read_as_the_file_of_its_rook_on_its_wing() {
  let rights = read("1rkb2r1/p1pppp2/8/1pP4p/7P/q2PP1P1/b1PB4/R1KB2R1 w Ggb - 5 21").castling();
  assert_eq!(rights.rook_file(Color::White, Wing::King), Some(File::G));
  // The rook on a1 came from b1 and holds nothing.
  assert_eq!(rights.rook_file(Color::White, Wing::Queen), None);
  assert_eq!(rights.rook_file(Color::Black, Wing::King), Some(File::G));
  assert_eq!(rights.rook_file(Color::Black, Wing::Queen), Some(File::B));
}

/// The same position twice: its castling field first as other tools write it, with `K` and `Q`
/// for the rook nearest the edge on each wing, and then as the file of each rook.
const OTHER_SPELLINGS: [(&str, &str); 5] = [
  (
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1",
  ),
  (
    "bnrqkrnb/pppppppp/8/8/8/8/PPPPPPPP/BNRQKRNB w KQkq - 0 1",
    "bnrqkrnb/pppppppp/8/8/8/8/PPPPPPPP/BNRQKRNB w FCfc - 0 1",
  ),
  (
    "1rkb2r1/p1pppp2/8/1pP4p/7P/q2PP1P1/b1PB4/R1KB2R1 w Kkq - 5 21",
    "1rkb2r1/p1pppp2/8/1pP4p/7P/q2PP1P1/b1PB4/R1KB2R1 w Ggb - 5 21",
  ),
  // chess.com mixes the two in one field when a second rook stands outside the first.
  (
    "1r2k3/8/8/8/8/8/8/RR2K2R w KBb - 0 1",
    "1r2k3/8/8/8/8/8/8/RR2K2R w HBb - 0 1",
  ),
  // The order of the letters is not what says which right is which.
  (
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w qkQK - 0 1",
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1",
  ),
];

#[test]
fn a_castling_field_in_another_spelling_reads_as_the_same_rights() {
  for (theirs, ours) in OTHER_SPELLINGS {
    assert_eq!(read(theirs), read(ours), "{theirs}");
    assert_eq!(read(theirs).to_string(), ours);
  }
}

#[test]
fn a_castling_field_that_names_no_rook_is_refused() {
  let refused = |fen: &str, field: &str| {
    assert_eq!(
      fen.parse::<Position>(),
      Err(FenError::Castling(field.to_owned())),
      "{fen}"
    );
  };
  // No rook at all on the wing asked for.
  refused("4k3/8/8/8/8/8/8/4K3 w K - 0 1", "K");
  refused("4k3/8/8/8/8/8/8/4K2R w Q - 0 1", "Q");
  refused("4k3/8/8/8/8/8/8/R3K3 w K - 0 1", "K");
  // The king has left its back rank.
  refused("4k3/8/8/8/8/8/4K3/7R w K - 0 1", "K");
  // The same right twice, in either spelling.
  refused("4k3/8/8/8/8/8/8/4K2R w KK - 0 1", "KK");
  refused("4k3/8/8/8/8/8/8/4K2R w KH - 0 1", "KH");
  // Not a letter a castling field uses.
  refused("4k3/8/8/8/8/8/8/4K2R w X - 0 1", "X");
  refused("4k3/8/8/8/8/8/8/4K2R w K- - 0 1", "K-");
}

/// Positions as Stockfish 19 wrote them, in which a pawn has just moved two squares and a pawn
/// beside it can take it in passing. The last is in check from the pawn that moved, and taking
/// it is a way out.
const EN_PASSANT_ON: [(&str, &str); 4] = [
  (
    "rnbqkbnr/ppp1pppp/8/8/3pP3/8/PPPP1PPP/RNBQKBNR b HAha e3 0 3",
    "e3",
  ),
  (
    "n5k1/6p1/3p2P1/1p1Pp1pQ/2P5/8/P5P1/R1N2K2 w - e6 0 27",
    "e6",
  ),
  (
    "brkbn1rn/pppppp1p/7q/8/3PPPp1/6N1/PPP3PP/BRKBNQR1 b GBgb f3 0 4",
    "f3",
  ),
  ("8/8/8/5k2/3pP3/8/8/4K3 b - e3 0 1", "e3"),
];

#[test]
fn the_en_passant_square_is_kept_when_a_pawn_can_take_there() {
  for (fen, square) in EN_PASSANT_ON {
    let position = read(fen);
    assert_eq!(position.en_passant(), Some(at(square)), "{fen}");
    assert_eq!(position.to_string(), fen);
  }
}

#[test]
fn an_en_passant_square_that_no_double_step_left_is_refused() {
  let refused = |fen: &str, square: &str| {
    assert_eq!(
      fen.parse::<Position>(),
      Err(FenError::Position(PositionError::EnPassant(at(square)))),
      "{fen}"
    );
  };
  // It is White's move, so the pawn that moved was Black's and passed over the sixth rank.
  refused(
    "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR w HAha e3 0 1",
    "e3",
  );
  // No pawn stands in front of the square.
  refused("4k3/8/8/8/8/8/8/4K3 b - e3 0 1", "e3");
  // The pawn in front is the wrong color.
  refused("4k3/8/8/8/4p3/8/8/4K3 b - e3 0 1", "e3");
  // Something stands on the square the pawn passed over.
  refused("4k3/8/8/8/4P3/4N3/8/4K3 b - e3 0 1", "e3");
  // Something stands on the square the pawn came from.
  refused("4k3/8/8/8/4P3/8/4N3/4K3 b - e3 0 1", "e3");
}

#[test]
fn an_en_passant_field_that_names_no_square_is_refused() {
  for field in ["e9", "x", "e33", "--"] {
    let fen = format!("4k3/8/8/8/4P3/8/8/4K3 b - {field} 0 1");
    assert_eq!(
      fen.parse::<Position>(),
      Err(FenError::EnPassant(field.to_owned())),
      "{fen}"
    );
  }
}

/// A square another tool wrote where no pawn can legally take: the FEN first as it was written,
/// then as we write it. Stockfish 19 drops the square in each of these too.
const EN_PASSANT_OFF: [(&str, &str); 4] = [
  // No pawn stands beside the one that moved.
  (
    "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
    "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b HAha - 0 1",
  ),
  // Taking would lift both pawns off the fourth rank and leave the king to the rook.
  (
    "8/8/8/8/k2pP2R/8/8/4K3 b - e3 0 1",
    "8/8/8/8/k2pP2R/8/8/4K3 b - - 0 1",
  ),
  // The pawn that could take is pinned to its king down the file.
  (
    "3k4/8/8/8/3pP3/8/8/3RK3 b - e3 0 1",
    "3k4/8/8/8/3pP3/8/8/3RK3 b - - 0 1",
  ),
  // The king is in check from a knight, and taking the pawn does nothing about that.
  (
    "4k3/8/5N2/8/3pP3/8/8/4K3 b - e3 0 1",
    "4k3/8/5N2/8/3pP3/8/8/4K3 b - - 0 1",
  ),
];

#[test]
fn the_en_passant_square_is_dropped_when_no_pawn_can_legally_take_there() {
  for (theirs, ours) in EN_PASSANT_OFF {
    let position = read(theirs);
    assert_eq!(position.en_passant(), None, "{theirs}");
    assert_eq!(position.to_string(), ours);
    assert_eq!(position, read(ours));
  }
}

fn refused(fen: &str) -> FenError {
  match fen.parse::<Position>() {
    Ok(position) => panic!("{fen} was read as {position}"),
    Err(error) => error,
  }
}

#[test]
fn text_that_is_not_six_fields_is_refused() {
  assert_eq!(refused(""), FenError::Fields(0));
  assert_eq!(refused("4k3/8/8/8/8/8/8/4K3 w - -"), FenError::Fields(4));
  assert_eq!(
    refused("4k3/8/8/8/8/8/8/4K3 w - - 0 1 1"),
    FenError::Fields(7)
  );
}

#[test]
fn pieces_that_are_not_on_eight_ranks_of_eight_squares_are_refused() {
  for field in [
    // Seven ranks, then nine, then one that is empty.
    "4k3/8/8/8/8/8/4K3",
    "4k3/8/8/8/8/8/8/8/4K3",
    "4k3//8/8/8/8/8/4K3",
    // Nine squares on a rank, then seven.
    "4k4/8/8/8/8/8/8/4K3",
    "4k2/8/8/8/8/8/8/4K3",
    "4k3/8/8/8/8/8/8/4K3P",
    // A digit that counts no squares, and one that counts too many.
    "4k3/08/8/8/8/8/8/4K3",
    "4k3/9/8/8/8/8/8/4K3",
    // A letter that is no piece.
    "4k3/8/8/8/8/8/8/4X3",
  ] {
    assert_eq!(
      refused(&format!("{field} w - - 0 1")),
      FenError::Placement(field.to_owned())
    );
  }
}

#[test]
fn a_side_to_move_that_is_neither_color_is_refused() {
  for field in ["W", "white", "x", "-"] {
    assert_eq!(
      refused(&format!("4k3/8/8/8/8/8/8/4K3 {field} - - 0 1")),
      FenError::Turn(field.to_owned())
    );
  }
}

#[test]
fn a_counter_that_is_not_a_count_is_refused() {
  for field in ["x", "-1", "1.5", "70000"] {
    assert_eq!(
      refused(&format!("4k3/8/8/8/8/8/8/4K3 w - - {field} 1")),
      FenError::HalfmoveClock(field.to_owned())
    );
  }
  // The first move of a game is move 1.
  for field in ["x", "-1", "0", "70000"] {
    assert_eq!(
      refused(&format!("4k3/8/8/8/8/8/8/4K3 w - - 0 {field}")),
      FenError::FullmoveNumber(field.to_owned())
    );
  }
}

#[test]
fn a_board_without_one_king_a_side_is_refused() {
  let kings = |color, count| FenError::Position(PositionError::Kings { color, count });
  assert_eq!(
    refused("8/8/8/8/8/8/8/4K3 w - - 0 1"),
    kings(Color::Black, 0)
  );
  assert_eq!(
    refused("4k3/8/8/8/8/8/8/8 w - - 0 1"),
    kings(Color::White, 0)
  );
  assert_eq!(
    refused("4k3/8/8/8/8/8/8/3K1K2 w - - 0 1"),
    kings(Color::White, 2)
  );
}

#[test]
fn a_side_with_more_than_eight_pawns_is_refused() {
  assert_eq!(
    refused("4k3/8/8/8/8/P7/PPPPPPPP/4K3 w - - 0 1"),
    FenError::Position(PositionError::TooManyPawns {
      color: Color::White,
      count: 9
    })
  );
}

#[test]
fn a_side_with_more_pieces_than_its_missing_pawns_could_have_become_is_refused() {
  let promoted = |color, count| FenError::Position(PositionError::TooManyPromoted { color, count });
  // A second queen, and all eight pawns still on the board.
  assert_eq!(
    refused("4k3/8/8/8/8/8/PPPPPPPP/QQ2K3 w - - 0 1"),
    promoted(Color::White, 1)
  );
  // A third rook and a third knight, and one pawn missing.
  assert_eq!(
    refused("rrrnnnk1/ppppppp1/8/8/8/8/8/4K3 w - - 0 1"),
    promoted(Color::Black, 2)
  );
  // Nine queens is what eight pawns and a queen can come to.
  read("4k3/8/8/8/8/QQQQ4/QQQQQ3/4K3 b - - 0 1");
  // And a start has nothing promoted at all.
  read("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1");
}

#[test]
fn a_pawn_on_a_back_rank_is_refused() {
  assert_eq!(
    refused("4k2P/8/8/8/8/8/8/4K3 w - - 0 1"),
    FenError::Position(PositionError::PawnOnBackRank(at("h8")))
  );
  assert_eq!(
    refused("4k3/8/8/8/8/8/8/p3K3 w - - 0 1"),
    FenError::Position(PositionError::PawnOnBackRank(at("a1")))
  );
}

#[test]
fn a_right_to_castle_needs_its_own_rook_on_the_file_it_names() {
  let castling =
    |color, wing, file| FenError::Position(PositionError::Castling { color, wing, file });
  // Nothing stands on g1.
  assert_eq!(
    refused("4k3/8/8/8/8/8/8/4K2R w G - 0 1"),
    castling(Color::White, Wing::King, File::G)
  );
  // The rook on h1 is Black's.
  assert_eq!(
    refused("4k3/8/8/8/8/8/8/4K2r w H - 0 1"),
    castling(Color::White, Wing::King, File::H)
  );
  // The file named is the king's own.
  assert_eq!(
    refused("4k3/8/8/8/8/8/8/R3K2R w E - 0 1"),
    castling(Color::White, Wing::Queen, File::E)
  );
  assert_eq!(
    refused("r3k3/8/8/8/8/8/8/4K3 w h - 0 1"),
    castling(Color::Black, Wing::King, File::H)
  );
}

#[test]
fn a_position_where_the_side_that_just_moved_is_in_check_is_refused() {
  assert_eq!(
    refused("4k3/8/8/8/8/8/4R3/4K3 w - - 0 1"),
    FenError::Position(PositionError::OpponentInCheck(Color::Black))
  );
  assert_eq!(
    refused("4k3/4r3/8/8/8/8/8/4K3 b - - 0 1"),
    FenError::Position(PositionError::OpponentInCheck(Color::White))
  );
  // A side may be in check when it is that side's move.
  read("4k3/4r3/8/8/8/8/8/4K3 w - - 0 1");
}
