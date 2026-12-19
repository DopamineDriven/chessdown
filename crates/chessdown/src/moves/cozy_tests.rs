//! The moves of this crate against those of `cozy-chess`, which other hands wrote.
//!
//! Both write a move the same way, a castle included, so lists of moves are compared as text.
//! Positions are compared by reading the FEN `cozy-chess` writes: it puts down an en passant
//! square after every double step, and reading drops one that no pawn can use.

use cozy_chess::Board;
use proptest::prelude::*;

use crate::moves::Move;
use crate::perft::perft;
use crate::position::Position;
use crate::start::ScharnaglId;

fn id(number: u16) -> ScharnaglId {
  ScharnaglId::try_from(number).expect("a number from 0 to 959")
}

fn sorted(moves: impl IntoIterator<Item = String>) -> Vec<String> {
  let mut moves: Vec<String> = moves.into_iter().collect();
  moves.sort();
  moves
}

fn ours(position: &Position) -> Vec<String> {
  sorted(position.legal_moves().iter().map(Move::to_string))
}

fn theirs(board: &Board) -> Vec<String> {
  let mut moves = Vec::new();
  board.generate_moves(|from_one_piece| {
    moves.extend(from_one_piece.into_iter().map(|mv| mv.to_string()));
    false
  });
  sorted(moves)
}

fn their_perft(board: &Board, depth: u32) -> u64 {
  if depth == 0 {
    return 1;
  }
  let mut sequences = 0;
  board.generate_moves(|from_one_piece| {
    for mv in from_one_piece {
      let mut after = board.clone();
      after.play_unchecked(mv);
      sequences += their_perft(&after, depth - 1);
    }
    false
  });
  sequences
}

#[test]
fn every_start_has_the_moves_and_replies_cozy_chess_gives_it() {
  for number in 0..960 {
    let position = Position::start(id(number));
    let board = Board::chess960_startpos(u32::from(number));
    assert_eq!(ours(&position), theirs(&board), "{number}");
    assert_eq!(perft(&position, 2), their_perft(&board, 2), "{number}");
  }
}

/// Run with `cargo test --release -- --ignored`.
#[test]
#[ignore = "counts some 190 million positions, which wants an optimized build"]
fn every_start_counts_four_moves_deep_as_cozy_chess_does() {
  for number in 0..960 {
    let position = Position::start(id(number));
    let board = Board::chess960_startpos(u32::from(number));
    assert_eq!(perft(&position, 4), their_perft(&board, 4), "{number}");
  }
}

proptest! {
  #![proptest_config(ProptestConfig::with_cases(256))]

  /// A game of up to a hundred moves from any start, each move picked at random from the
  /// legal ones. A hundred is as far as `cozy-chess` counts moves without a capture or a pawn
  /// move, so the two counts cannot part.
  #[test]
  fn a_random_game_goes_as_cozy_chess_plays_it(
    number in 0..960_u16,
    picks in prop::collection::vec(any::<prop::sample::Index>(), 0..100),
  ) {
    let mut position = Position::start(id(number));
    let mut board = Board::chess960_startpos(u32::from(number));
    for pick in picks {
      let moves = ours(&position);
      prop_assert_eq!(&moves, &theirs(&board), "the moves in {}", position);
      if moves.is_empty() {
        break;
      }
      let text = pick.get(&moves);
      position = position
        .play(text.parse().expect("a move from our own list"))
        .expect("a move from the list of legal ones");
      board.play(text.parse().expect("a move cozy-chess wrote the same way"));
      let read: Position = format!("{board:#}").parse().expect("a position cozy-chess wrote");
      prop_assert_eq!(position, read, "after {}", text);
    }
  }
}
