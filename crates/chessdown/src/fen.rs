//! A position as one line of text.
//!
//! A FEN has six fields: the pieces rank by rank from the eighth, the side to move, the rights
//! to castle, the en passant square, and the two counters.

use std::fmt::{self, Write};
use std::str::FromStr;

use crate::bitboard::Bitboard;
use crate::castling::{CastlingRights, Wing};
use crate::error::FenError;
use crate::piece::{Color, Piece, Role};
use crate::position::{Placement, Position, Setup};
use crate::square::{File, Rank, Square};

impl FromStr for Position {
  type Err = FenError;

  fn from_str(fen: &str) -> Result<Position, FenError> {
    let fields: Vec<&str> = fen.split_ascii_whitespace().collect();
    let [
      placement,
      turn,
      castling,
      en_passant,
      halfmove_clock,
      fullmove_number,
    ] = fields[..]
    else {
      return Err(FenError::Fields(fields.len()));
    };
    let placement = read_placement(placement)?;
    let position = Position::new(Setup {
      placement,
      turn: read_turn(turn)?,
      castling: read_castling(castling, &placement)?,
      en_passant: read_en_passant(en_passant)?,
      halfmove_clock: halfmove_clock
        .parse()
        .map_err(|_| FenError::HalfmoveClock(halfmove_clock.to_owned()))?,
      // The first move of a game is move 1.
      fullmove_number: fullmove_number
        .parse()
        .ok()
        .filter(|number| *number >= 1)
        .ok_or_else(|| FenError::FullmoveNumber(fullmove_number.to_owned()))?,
    })?;
    Ok(position)
  }
}

/// The pieces, from a field that lists the eighth rank first and each rank from the a-file. A
/// digit stands for that many empty squares.
fn read_placement(field: &str) -> Result<Placement, FenError> {
  let refused = || FenError::Placement(field.to_owned());
  let rows: Vec<&str> = field.split('/').collect();
  if rows.len() != Rank::ALL.len() {
    return Err(refused());
  }
  Rank::ALL
    .into_iter()
    .rev()
    .zip(rows)
    .try_fold(Placement::EMPTY, |placement, (rank, row)| {
      let (placement, files) =
        row
          .chars()
          .try_fold((placement, 0_u8), |(placement, file), letter| {
            let (placement, taken) = match letter.to_digit(10) {
              Some(empty) => (placement, u8::try_from(empty).map_err(|_| refused())?),
              None => {
                let piece = Piece::from_char(letter).ok_or_else(refused)?;
                let file = File::from_index(file).ok_or_else(refused)?;
                (placement.with(Square::new(file, rank), piece), 1)
              }
            };
            // A rank has eight squares. A zero stands for none and is not a way to write that.
            match file + taken {
              files @ 1..=8 if taken > 0 => Ok((placement, files)),
              _ => Err(refused()),
            }
          })?;
      if files == 8 {
        Ok(placement)
      } else {
        Err(refused())
      }
    })
}

fn read_turn(field: &str) -> Result<Color, FenError> {
  match field {
    "w" => Ok(Color::White),
    "b" => Ok(Color::Black),
    _ => Err(FenError::Turn(field.to_owned())),
  }
}

/// The rights to castle, from a field that has a letter for each: upper case for White's.
///
/// Three spellings are in use, and one field may mix them. `K` and `Q` mean the rook nearest
/// the edge of the board on that side of the king, which is all ordinary chess needs. A file
/// letter, `A` to `H`, names the rook's file outright: Shredder-FEN writes every right that
/// way, and X-FEN only a right whose rook is not the outermost.
fn read_castling(field: &str, placement: &Placement) -> Result<CastlingRights, FenError> {
  if field == "-" {
    return Ok(CastlingRights::NONE);
  }
  let refused = || FenError::Castling(field.to_owned());
  field
    .chars()
    .try_fold(CastlingRights::NONE, |rights, letter| {
      let color = if letter.is_ascii_uppercase() {
        Color::White
      } else {
        Color::Black
      };
      let rank = color.back_rank();
      let king = placement
        .king(color)
        .filter(|king| king.rank() == rank)
        .ok_or_else(refused)?
        .file();
      let rooks = placement.of(color, Role::Rook) & Bitboard::rank(rank);
      let rook = match letter.to_ascii_lowercase() {
        'k' => rooks.last().map(Square::file).filter(|rook| *rook > king),
        'q' => rooks.first().map(Square::file).filter(|rook| *rook < king),
        file => File::from_char(file),
      }
      .ok_or_else(refused)?;
      let wing = if rook > king { Wing::King } else { Wing::Queen };
      match rights.rook_file(color, wing) {
        Some(_) => Err(refused()),
        None => Ok(rights.with(color, wing, rook)),
      }
    })
}

fn read_en_passant(field: &str) -> Result<Option<Square>, FenError> {
  match field {
    "-" => Ok(None),
    square => square
      .parse()
      .map(Some)
      .map_err(|_| FenError::EnPassant(field.to_owned())),
  }
}

/// The rights to castle as Shredder-FEN writes them: the file of each rook, upper case for
/// White's, the king's wing before the queen's.
fn write_castling(f: &mut fmt::Formatter<'_>, rights: CastlingRights) -> fmt::Result {
  if rights == CastlingRights::NONE {
    return f.write_char('-');
  }
  for color in Color::ALL {
    for wing in Wing::ALL {
      if let Some(rook) = rights.rook_file(color, wing) {
        f.write_char(match color {
          Color::White => rook.char().to_ascii_uppercase(),
          Color::Black => rook.char(),
        })?;
      }
    }
  }
  Ok(())
}

impl fmt::Display for Position {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    for rank in Rank::ALL.into_iter().rev() {
      let mut empty = 0;
      for file in File::ALL {
        match self.piece_at(Square::new(file, rank)) {
          Some(piece) => {
            if empty > 0 {
              write!(f, "{empty}")?;
              empty = 0;
            }
            f.write_char(piece.char())?;
          }
          None => empty += 1,
        }
      }
      if empty > 0 {
        write!(f, "{empty}")?;
      }
      if rank != Rank::First {
        f.write_char('/')?;
      }
    }
    let turn = match self.turn() {
      Color::White => 'w',
      Color::Black => 'b',
    };
    write!(f, " {turn} ")?;
    write_castling(f, self.castling())?;
    match self.en_passant() {
      Some(square) => write!(f, " {square}")?,
      None => f.write_str(" -")?,
    }
    write!(f, " {} {}", self.halfmove_clock(), self.fullmove_number())
  }
}

#[cfg(test)]
mod tests;
