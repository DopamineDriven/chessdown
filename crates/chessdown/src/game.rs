//! A game: its start, the moves played, and what has come of it.
//!
//! The record keeps the position after every move. So taking a move back needs nothing undone:
//! the position before it is still there, with the right to castle the move gave up. And a
//! position coming again is found by looking at the ones kept.

use crate::described::Described;
use crate::error::{IllegalMove, PlayError};
use crate::moves::Move;
use crate::piece::Color;
use crate::position::Position;
use crate::start::ScharnaglId;

/// How often a position has to have stood for the game to end by itself.
const FIVEFOLD: usize = 5;

/// How many moves without a capture or a pawn move, counted singly, end the game by itself:
/// seventy-five by each side.
const SEVENTY_FIVE_MOVES: u16 = 150;

/// What has come of a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
  /// It can go on.
  Ongoing,
  /// The side to move is in check and has no move. The other side has won.
  Checkmate { winner: Color },
  /// It has ended with no winner.
  Draw(DrawReason),
}

/// Why a game is drawn without anyone saying so.
///
/// A position that has stood three times, and fifty moves without a capture or a pawn move,
/// end nothing here. A player may claim a draw then and need not. [`View::repetitions`] and
/// [`Position::halfmove_clock`] say when that is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrawReason {
  /// The side to move is not in check and has no move.
  Stalemate,
  /// Neither side has the pieces to mate: [`Position::is_insufficient_material`].
  InsufficientMaterial,
  /// The position stands for the fifth time.
  FivefoldRepetition,
  /// Each side has made seventy-five moves since a pawn moved or a piece was taken.
  SeventyFiveMoves,
}

/// One position of a game, with what the game knows about it and the position alone does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View<'a> {
  /// How many moves were played to reach it. The start is 0.
  pub ply: usize,
  pub position: &'a Position,
  /// The move that gave it. The start has none.
  pub last_move: Option<&'a Described>,
  /// How often it has stood in the game up to here, this time included.
  pub repetitions: usize,
}

/// A game from its start to the move last played.
///
/// Moves are played with [`Game::play`], taken back one at a time with [`Game::undo`] and put
/// back with [`Game::redo`]. Those three change the game, and [`Game::revision`] counts each
/// change. [`Game::inspect`] looks at any earlier position and changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
  start: Position,
  /// Every move played, in order. Those taken back stay at the end until another is played
  /// in their place.
  moves: Vec<Described>,
  /// How many of the moves stand.
  live: usize,
  revision: u32,
}

impl Game {
  /// A game that begins at a position: one of the 960 starts, or any other.
  pub fn new(start: Position) -> Game {
    Game {
      start,
      moves: Vec::new(),
      live: 0,
      revision: 0,
    }
  }

  /// The position the game began at.
  pub fn start(&self) -> &Position {
    &self.start
  }

  /// The number of the start, when the game began at one of the 960.
  pub fn start_id(&self) -> Option<ScharnaglId> {
    ScharnaglId::of(&self.start)
  }

  /// The moves that stand, in order.
  pub fn moves(&self) -> &[Described] {
    self.moves.get(..self.live).unwrap_or(&self.moves)
  }

  /// How many moves stand.
  pub fn ply(&self) -> usize {
    self.live
  }

  /// The position the game has reached.
  pub fn position(&self) -> &Position {
    self.moves().last().map_or(&self.start, |last| &last.after)
  }

  /// A number that goes up by one each time a move is played, taken back or put back. A move
  /// that is refused leaves it alone, as does taking back when no move stands. Two looks at a
  /// game that find the same number have seen the same game.
  pub fn revision(&self) -> u32 {
    self.revision
  }

  /// Whether a move stands that can be taken back.
  pub fn can_undo(&self) -> bool {
    self.live > 0
  }

  /// Whether a move was taken back that can be put back.
  pub fn can_redo(&self) -> bool {
    self.live < self.moves.len()
  }

  /// Plays a move and gives it back told in full. Moves that were taken back are dropped: the
  /// game goes on from here another way.
  ///
  /// A move the position does not allow is refused, and so is any move once the game has
  /// ended. The game is then as it was.
  pub fn play(&mut self, mv: Move) -> Result<&Described, PlayError> {
    if self.status() != Status::Ongoing {
      return Err(PlayError::GameOver);
    }
    let played = self
      .position()
      .describe(mv)
      .map_err(|IllegalMove(mv)| PlayError::Illegal(mv))?;
    self.moves.truncate(self.live);
    self.live = self.moves.len() + 1;
    self.revision = self.revision.wrapping_add(1);
    Ok(self.moves.push_mut(played))
  }

  /// Takes back the last move that stands. Says whether there was one.
  pub fn undo(&mut self) -> bool {
    let undone = self.can_undo();
    if undone {
      self.live -= 1;
      self.revision = self.revision.wrapping_add(1);
    }
    undone
  }

  /// Puts back the move last taken back. Says whether there was one.
  pub fn redo(&mut self) -> bool {
    let redone = self.can_redo();
    if redone {
      self.live += 1;
      self.revision = self.revision.wrapping_add(1);
    }
    redone
  }

  /// The position the game has reached, with what the game knows about it.
  pub fn live(&self) -> View<'_> {
    self.view(self.live, self.position())
  }

  /// The position after so many moves, from the start at 0 to the one the game has reached.
  /// A move that was taken back is not looked at.
  pub fn inspect(&self, ply: usize) -> Option<View<'_>> {
    self.at(ply).map(|position| self.view(ply, position))
  }

  /// What has come of the game: whether it can go on, and how it ended if it cannot.
  pub fn status(&self) -> Status {
    let position = self.position();
    if !position.has_legal_move() {
      return if position.is_check() {
        Status::Checkmate {
          winner: !position.turn(),
        }
      } else {
        Status::Draw(DrawReason::Stalemate)
      };
    }
    // A mate comes before all of these, the move that fills the count of seventy-five
    // included. Which of two reasons for a draw is given when both hold is this order.
    if position.is_insufficient_material() {
      Status::Draw(DrawReason::InsufficientMaterial)
    } else if self.repetitions(self.live, position) >= FIVEFOLD {
      Status::Draw(DrawReason::FivefoldRepetition)
    } else if position.halfmove_clock() >= SEVENTY_FIVE_MOVES {
      Status::Draw(DrawReason::SeventyFiveMoves)
    } else {
      Status::Ongoing
    }
  }

  /// The position after so many of the moves that stand.
  fn at(&self, ply: usize) -> Option<&Position> {
    match ply.checked_sub(1) {
      None => Some(&self.start),
      Some(index) => self.moves().get(index).map(|played| &played.after),
    }
  }

  fn view<'a>(&'a self, ply: usize, position: &'a Position) -> View<'a> {
    View {
      ply,
      position,
      last_move: ply.checked_sub(1).and_then(|index| self.moves().get(index)),
      repetitions: self.repetitions(ply, position),
    }
  }

  /// How often the position after so many moves has stood up to then, that time included.
  fn repetitions(&self, ply: usize, position: &Position) -> usize {
    // A capture or a pawn move cannot be taken back on the board, so no position before the
    // last of them can come again, and the halfmove clock says how long ago that was. The
    // side to move is the same every second ply.
    let back = usize::from(position.halfmove_clock()).min(ply);
    (0..=back)
      .step_by(2)
      .filter_map(|plies| self.at(ply - plies))
      .filter(|earlier| earlier.same_position(position))
      .count()
  }
}

#[cfg(test)]
mod tests;
