//! Counting the ways a game can go on from a position.
//!
//! The count of every sequence of legal moves of a given length is how move generation is
//! checked: published counts exist for many positions, and one move too many or too few
//! anywhere below changes the total.

use crate::position::Position;

/// With the `parallel` feature, the depth from which the first moves are shared out among
/// threads. Shallower than this, handing the work out costs more than doing it.
#[cfg(feature = "parallel")]
const PARALLEL_DEPTH: u32 = 4;

/// How many sequences of legal moves, this many moves long, start from a position. There is
/// one of no moves.
///
/// With the `parallel` feature a deep count is split by its first move and the parts are
/// counted on several threads. The total is the same either way.
pub fn perft(position: &Position, depth: u32) -> u64 {
  #[cfg(feature = "parallel")]
  if depth >= PARALLEL_DEPTH {
    return shared_out(position, depth);
  }
  count(position, depth)
}

fn count(position: &Position, depth: u32) -> u64 {
  let mut sequences = 0;
  match depth {
    0 => sequences = 1,
    // At the last move the moves are counted and none is looked into.
    1 => position.each_legal(|_| sequences += 1),
    _ => position.each_legal(|legal| sequences += count(&legal.after, depth - 1)),
  }
  sequences
}

#[cfg(feature = "parallel")]
fn shared_out(position: &Position, depth: u32) -> u64 {
  use rayon::prelude::*;

  let mut afters = Vec::new();
  position.each_legal(|legal| afters.push(legal.after));
  afters.par_iter().map(|after| count(after, depth - 1)).sum()
}

#[cfg(test)]
mod tests;
