//! A move as a person writes it: `Nf3`, `exd5`, `O-O`, `a8=Q+`.
//!
//! The notation says the kind of piece and where it goes, and no more about where it came
//! from than is needed to tell it from the other legal moves. So one is written, and read, in
//! a position, against that position's legal moves.
//!
//! Writing is exact. Reading is forgiving: text is taken for the one legal move that fits what
//! it says, so a move written more fully than it needs, or without its mark for a capture or a
//! check, is still read. Text that fits no legal move, or more than one, is refused.

use crate::castling::Wing;
use crate::error::{IllegalMove, SanError};
use crate::moves::{Kind, Legal, Move};
use crate::piece::Role;
use crate::position::Position;
use crate::square::{File, Rank, Square};

impl Position {
  /// A legal move in standard algebraic notation, with `+` for a check and `#` for a mate. A
  /// castle is `O-O` toward the h-file and `O-O-O` toward the a-file, wherever the king and
  /// rook start.
  pub fn san(&self, mv: Move) -> Result<String, IllegalMove> {
    let legals = self.legals();
    legals
      .iter()
      .find(|legal| legal.mv == mv)
      .map(|legal| write(&legals, legal))
      .ok_or(IllegalMove(mv))
  }

  /// The legal move that standard algebraic notation names here.
  pub fn parse_san(&self, text: &str) -> Result<Move, SanError> {
    parse(&self.legals(), text)
  }
}

/// The notation of one of a position's legal moves, given all of them.
pub(crate) fn write(legals: &[Legal], legal: &Legal) -> String {
  let Move {
    from,
    to,
    promotion,
  } = legal.mv;
  let mut san = String::new();
  match (legal.kind, legal.role) {
    (Kind::Castle(Wing::King), _) => san.push_str("O-O"),
    (Kind::Castle(Wing::Queen), _) => san.push_str("O-O-O"),
    (_, Role::Pawn) => {
      // A pawn has no letter. One that takes is known by the file it leaves.
      if legal.captured.is_some() {
        san.push(from.file().char());
        san.push('x');
      }
      san.push_str(&to.to_string());
      if let Some(role) = promotion {
        san.push('=');
        san.push(role.char().to_ascii_uppercase());
      }
    }
    (_, role) => {
      san.push(role.char().to_ascii_uppercase());
      // The squares other pieces of the same kind could come to this square from. A piece
      // that is pinned is not among them, since its move is not legal.
      let twins: Vec<Square> = legals
        .iter()
        .filter(|other| {
          other.role == role
            && other.mv.to == to
            && other.mv.from != from
            && !matches!(other.kind, Kind::Castle(_))
        })
        .map(|other| other.mv.from)
        .collect();
      if !twins.is_empty() {
        // The file tells them apart when no twin shares it. Failing that the rank does, when
        // no twin shares that. Failing both, the whole square.
        if twins.iter().all(|twin| twin.file() != from.file()) {
          san.push(from.file().char());
        } else if twins.iter().all(|twin| twin.rank() != from.rank()) {
          san.push(from.rank().char());
        } else {
          san.push_str(&from.to_string());
        }
      }
      if legal.captured.is_some() {
        san.push('x');
      }
      san.push_str(&to.to_string());
    }
  }
  if legal.after.is_check() {
    san.push(if legal.after.has_legal_move() {
      '+'
    } else {
      '#'
    });
  }
  san
}

/// The one legal move a notation fits.
pub(crate) fn parse(legals: &[Legal], text: &str) -> Result<Move, SanError> {
  // The marks after a move say what it does, or what someone thought of it. None of them says
  // which move it is.
  let body = text.trim_end_matches(['+', '#', '!', '?']);
  let wanted = Wanted::read(body).ok_or_else(|| SanError::Unreadable(text.to_owned()))?;
  let mut fitting = legals.iter().filter(|legal| wanted.fits(legal));
  match (fitting.next(), fitting.next()) {
    (Some(legal), None) => Ok(legal.mv),
    (None, _) => Err(SanError::Illegal(text.to_owned())),
    (Some(_), Some(_)) => Err(SanError::Ambiguous(text.to_owned())),
  }
}

/// What a notation says about its move.
enum Wanted {
  Castle(Wing),
  Step {
    role: Role,
    /// The file it leaves, when the notation says.
    file: Option<File>,
    /// The rank it leaves, when the notation says.
    rank: Option<Rank>,
    to: Square,
    promotion: Option<Role>,
  },
}

impl Wanted {
  /// Reads a notation with its trailing marks already off. A castle may be written with the
  /// letter O or with zeros.
  fn read(body: &str) -> Option<Wanted> {
    match body {
      "O-O" | "0-0" => return Some(Wanted::Castle(Wing::King)),
      "O-O-O" | "0-0-0" => return Some(Wanted::Castle(Wing::Queen)),
      _ => {}
    }
    // Read from the end: what a pawn becomes, with or without its `=`, and then the square.
    let (body, promotion) = match body.strip_suffix(['Q', 'R', 'B', 'N']) {
      Some(rest) => {
        let letter = body.chars().next_back()?.to_ascii_lowercase();
        (
          rest.strip_suffix('=').unwrap_or(rest),
          Role::from_char(letter),
        )
      }
      None => (body, None),
    };
    let split = body.len().checked_sub(2)?;
    let to = body.get(split..)?.parse().ok()?;
    // And then from the start: the piece, the file and the rank it leaves, and the mark for a
    // capture. Each may be missing, and nothing else may be there.
    let mut rest = body.get(..split)?;
    let role = match rest.chars().next() {
      Some(letter @ ('N' | 'B' | 'R' | 'Q' | 'K')) => {
        rest = rest.get(1..)?;
        Role::from_char(letter.to_ascii_lowercase())?
      }
      _ => Role::Pawn,
    };
    let file = rest.chars().next().and_then(File::from_char);
    if file.is_some() {
      rest = rest.get(1..)?;
    }
    let rank = rest.chars().next().and_then(Rank::from_char);
    if rank.is_some() {
      rest = rest.get(1..)?;
    }
    if !matches!(rest, "" | "x") {
      return None;
    }
    Some(Wanted::Step {
      role,
      // A pawn that is not said to leave another file moves along its own.
      file: match role {
        Role::Pawn => file.or(Some(Square::file(to))),
        _ => file,
      },
      rank,
      to,
      promotion,
    })
  }

  fn fits(&self, legal: &Legal) -> bool {
    match *self {
      Wanted::Castle(wing) => legal.kind == Kind::Castle(wing),
      Wanted::Step {
        role,
        file,
        rank,
        to,
        promotion,
      } => {
        !matches!(legal.kind, Kind::Castle(_))
          && legal.role == role
          && legal.mv.to == to
          && legal.mv.promotion == promotion
          && file.is_none_or(|file| legal.mv.from.file() == file)
          && rank.is_none_or(|rank| legal.mv.from.rank() == rank)
      }
    }
  }
}

#[cfg(test)]
mod tests;
