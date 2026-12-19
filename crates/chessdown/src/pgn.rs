//! A game as text: its tags and its moves, as a PGN file holds them.
//!
//! [`Game::pgn`] writes a game. It always writes where the game started, since a Chess960 game
//! cannot be replayed without it. Names, a date and anything else are the caller's to give.
//!
//! [`PgnReader`] reads the games of a file one after another. It takes each game's tags and
//! its main line, and keeps nothing else: comments, side lines, the marks a reviewer leaves
//! and the move numbers are passed over. That is enough to replay a game someone played, which
//! is what it is for.

use crate::error::{PgnError, SanError};
use crate::game::{Game, Status};
use crate::piece::Color;
use crate::position::Position;
use crate::start::ScharnaglId;

/// The four ways a PGN ends a game: White won, Black won, a draw, and not known or not over.
const RESULTS: [&str; 4] = ["1-0", "0-1", "1/2-1/2", "*"];

/// The tags every game is written with, before its result, each with what stands for a value
/// that is not known.
const ROSTER: [(&str, &str); 6] = [
  ("Event", "?"),
  ("Site", "?"),
  ("Date", "????.??.??"),
  ("Round", "?"),
  ("White", "?"),
  ("Black", "?"),
];

/// The tags the game itself decides. One the caller gives under these names is not written,
/// except a result.
const DECIDED: [&str; 4] = ["Result", "Variant", "SetUp", "FEN"];

/// The longest line the moves are written on.
const WIDTH: usize = 79;

impl Game {
  /// The game as a PGN: its tags, an empty line, and the moves that stand.
  ///
  /// The tags are a name and a value each. First come the seven every PGN has: `Event`, `Site`,
  /// `Date`, `Round`, `White` and `Black` as given, or a question mark for each that is not,
  /// and `Result`. Then `Variant`, `SetUp` and `FEN`, which say that this is Chess960 and
  /// where the game started. Then any other tag given, in the order given.
  ///
  /// The result is the one given when it is one of `1-0`, `0-1`, `1/2-1/2` and `*`. That is
  /// how a game that was resigned, or lost on time, gets its result: the board does not know.
  /// With none given the board's is written, and `*` for a game that can go on.
  pub fn pgn(&self, tags: &[(&str, &str)]) -> String {
    let given = |name: &str| {
      tags
        .iter()
        .find(|(given, _)| *given == name)
        .map(|(_, value)| *value)
    };
    let result = given("Result")
      .filter(|result| RESULTS.contains(result))
      .unwrap_or(match self.status() {
        Status::Checkmate {
          winner: Color::White,
        } => "1-0",
        Status::Checkmate {
          winner: Color::Black,
        } => "0-1",
        Status::Draw(_) => "1/2-1/2",
        Status::Ongoing => "*",
      });

    let mut pgn = String::new();
    for (name, unknown) in ROSTER {
      write_tag(&mut pgn, name, given(name).unwrap_or(unknown));
    }
    write_tag(&mut pgn, "Result", result);
    write_tag(&mut pgn, "Variant", "Chess960");
    write_tag(&mut pgn, "SetUp", "1");
    write_tag(&mut pgn, "FEN", &self.start().to_string());
    for (name, value) in tags {
      if !DECIDED.contains(name) && ROSTER.iter().all(|(known, _)| known != name) {
        write_tag(&mut pgn, name, value);
      }
    }
    pgn.push('\n');

    // The moves go on lines no longer than the standard asks, broken between words.
    let mut column = 0;
    let mut write_word = |word: &str| {
      if column > 0 && column + 1 + word.len() > WIDTH {
        pgn.push('\n');
        column = 0;
      } else if column > 0 {
        pgn.push(' ');
        column += 1;
      }
      pgn.push_str(word);
      column += word.len();
    };
    let mut before = self.start();
    for (index, played) in self.moves().iter().enumerate() {
      // White's move carries the number. Black's does only when the game starts with it.
      match before.turn() {
        Color::White => write_word(&format!("{}.", before.fullmove_number())),
        Color::Black if index == 0 => write_word(&format!("{}...", before.fullmove_number())),
        Color::Black => {}
      }
      write_word(&played.san);
      before = &played.after;
    }
    write_word(result);
    pgn.push('\n');
    pgn
  }
}

/// Writes one tag on its own line. A quote or a backslash in the value goes behind a backslash.
fn write_tag(pgn: &mut String, name: &str, value: &str) {
  pgn.push('[');
  pgn.push_str(name);
  pgn.push_str(" \"");
  for character in value.chars() {
    if matches!(character, '"' | '\\') {
      pgn.push('\\');
    }
    pgn.push(character);
  }
  pgn.push_str("\"]\n");
}

/// One game read from a PGN: its tags and the game its moves make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PgnGame {
  /// The tags, each a name and a value, in the order the file has them.
  pub tags: Vec<(String, String)>,
  /// The game, played from the position the `FEN` tag gives to its last move. With no such
  /// tag it starts as ordinary chess does.
  pub game: Game,
}

impl PgnGame {
  /// The value of a tag, when the game has it. A tag given twice is what it was first.
  ///
  /// `Result` is as the file has it and may say more than the board does: a game that was
  /// resigned has a winner there and a [`Status`] that can go on.
  pub fn tag(&self, name: &str) -> Option<&str> {
    self
      .tags
      .iter()
      .find(|(given, _)| given == name)
      .map(|(_, value)| value.as_str())
  }
}

/// One piece of a PGN that is not passed over.
enum Token<'a> {
  Tag {
    name: &'a str,
    value: String,
  },
  /// A move, a move number, a result, or the two first joined: `e4`, `12.`, `1-0`, `12.e4`.
  Word(&'a str),
}

/// The games of a PGN text, read one after another.
///
/// Each is a [`PgnGame`], or the reason it could not be read. A game that cannot be read does
/// not stop the ones after it.
///
/// A game is its tags and then its moves, and it ends at a result or where the next game's
/// tags begin. Passed over without being kept: comments in braces, comments from a semicolon
/// to the end of the line, side lines in round brackets however deep, marks such as `$2`, and
/// move numbers. A move is read as [`Position::parse_san`] reads one.
#[derive(Debug, Clone)]
pub struct PgnReader<'a> {
  text: &'a str,
  /// How far into the text the reader is, in bytes.
  at: usize,
  /// The line that is, counted from 1.
  line: usize,
  /// Whether the game being read has got to its moves.
  in_moves: bool,
}

impl<'a> PgnReader<'a> {
  /// A reader at the start of a text.
  pub fn new(text: &'a str) -> PgnReader<'a> {
    PgnReader {
      // Some programs begin a file with a mark of its byte order.
      text: text.strip_prefix('\u{feff}').unwrap_or(text),
      at: 0,
      line: 1,
      in_moves: false,
    }
  }

  fn rest(&self) -> &'a str {
    self.text.get(self.at..).unwrap_or("")
  }

  fn peek(&self) -> Option<char> {
    self.rest().chars().next()
  }

  fn bump(&mut self) -> Option<char> {
    let next = self.peek()?;
    self.at += next.len_utf8();
    if next == '\n' {
      self.line += 1;
    }
    Some(next)
  }

  /// Goes past everything up to and including the end of the line.
  fn skip_line(&mut self) {
    while self.bump().is_some_and(|next| next != '\n') {}
  }

  /// Goes past the spaces on this line.
  fn skip_spaces(&mut self) {
    while self.peek().is_some_and(|next| matches!(next, ' ' | '\t')) {
      self.bump();
    }
  }

  /// Goes past a comment in braces. It ends at the first closing brace.
  fn skip_comment(&mut self) -> Result<(), PgnError> {
    let line = self.line;
    loop {
      match self.bump() {
        Some('}') => return Ok(()),
        Some(_) => {}
        None => return Err(PgnError::Unclosed { line }),
      }
    }
  }

  /// Goes past a side line in round brackets, with the side lines inside it. A bracket inside
  /// a comment is part of the comment.
  fn skip_side_line(&mut self) -> Result<(), PgnError> {
    let line = self.line;
    let mut open = 0_usize;
    loop {
      match self.peek() {
        Some('{') => self.skip_comment()?,
        Some(';') => self.skip_line(),
        Some(next) => {
          self.bump();
          match next {
            '(' => open += 1,
            ')' => {
              open = open.saturating_sub(1);
              if open == 0 {
                return Ok(());
              }
            }
            _ => {}
          }
        }
        None => return Err(PgnError::Unclosed { line }),
      }
    }
  }

  /// Reads a tag, which is `[Name "value"]` on one line.
  fn tag(&mut self) -> Result<Token<'a>, PgnError> {
    let line = self.line;
    let tag = self.tag_on_this_line();
    if tag.is_none() {
      // What is left of the line is part of what was wrong.
      self.skip_line();
    }
    tag.ok_or(PgnError::Tag { line })
  }

  /// Reads a tag and stops at the first thing that is not part of one, without going past it.
  fn tag_on_this_line(&mut self) -> Option<Token<'a>> {
    self.bump();
    self.skip_spaces();
    let rest = self.rest();
    let end = rest
      .find(|next: char| !(next.is_ascii_alphanumeric() || next == '_'))
      .unwrap_or(rest.len());
    let name = rest.get(..end).filter(|name| !name.is_empty())?;
    self.at += end;
    self.skip_spaces();
    if self.peek()? != '"' {
      return None;
    }
    self.bump();
    let mut value = String::new();
    loop {
      match self.peek()? {
        '\n' | '\r' => return None,
        '"' => break,
        '\\' => {
          self.bump();
          // A backslash stands before a quote or another backslash, and is itself otherwise.
          match self.peek() {
            Some(escaped @ ('"' | '\\')) => {
              self.bump();
              value.push(escaped);
            }
            _ => value.push('\\'),
          }
        }
        next => {
          self.bump();
          value.push(next);
        }
      }
    }
    self.bump();
    self.skip_spaces();
    if self.peek()? != ']' {
      return None;
    }
    self.bump();
    Some(Token::Tag { name, value })
  }

  /// Reads a run of text up to a space or to where something else begins. The character the
  /// reader is at is always taken, whatever it is, so that reading a word always moves on.
  fn word(&mut self) -> &'a str {
    let rest = self.rest();
    let first = rest.chars().next().map_or(0, char::len_utf8);
    let end = rest
      .get(first..)
      .and_then(|after| {
        after.find(|next: char| next.is_whitespace() || matches!(next, '{' | '(' | '[' | ';' | '$'))
      })
      .map_or(rest.len(), |found| first + found);
    self.at += end;
    rest.get(..end).unwrap_or(rest)
  }

  /// The next tag or word, with everything that is neither passed over.
  fn token(&mut self) -> Result<Option<Token<'a>>, PgnError> {
    loop {
      let Some(next) = self.peek() else {
        return Ok(None);
      };
      match next {
        '{' => self.skip_comment()?,
        '(' => self.skip_side_line()?,
        ';' => self.skip_line(),
        '$' => {
          self.bump();
          while self.peek().is_some_and(|digit| digit.is_ascii_digit()) {
            self.bump();
          }
        }
        '[' => return self.tag().map(Some),
        next if next.is_whitespace() => {
          self.bump();
        }
        _ => return Ok(Some(Token::Word(self.word()))),
      }
    }
  }

  /// Reads one game: its tags, and its moves up to a result or to the next game's tags.
  fn game(&mut self) -> Result<Option<PgnGame>, PgnError> {
    self.in_moves = false;
    let mut tags = Vec::new();
    let mut start = None;
    let mut game = None;
    loop {
      let mark = (self.at, self.line);
      let Some(token) = self.token()? else {
        break;
      };
      let line = self.line;
      match token {
        Token::Tag { .. } if self.in_moves => {
          // This tag is the next game's. It is left where it was.
          (self.at, self.line) = mark;
          break;
        }
        Token::Tag { name, value } => {
          if name == "FEN" && start.is_none() {
            let position = value
              .parse::<Position>()
              .map_err(|source| PgnError::Start { line, source })?;
            start = Some(position);
          }
          tags.push((name.to_owned(), value));
        }
        Token::Word(word) => {
          self.in_moves = true;
          let san = without_number(word);
          if RESULTS.contains(&san) {
            break;
          }
          if !san.is_empty() {
            let game = game.get_or_insert_with(|| Game::new(start.unwrap_or_else(standard)));
            play(game, san, line)?;
          }
        }
      }
    }
    if tags.is_empty() && !self.in_moves {
      return Ok(None);
    }
    let game = game.unwrap_or_else(|| Game::new(start.unwrap_or_else(standard)));
    Ok(Some(PgnGame { tags, game }))
  }

  /// Goes past what is left of a game that could not be read: the rest of its tags, and its
  /// moves up to a result or to the next game's tags.
  fn skip_game(&mut self) {
    loop {
      let mark = (self.at, self.line);
      match self.token() {
        Ok(None) => return,
        Ok(Some(Token::Tag { .. })) if self.in_moves => {
          (self.at, self.line) = mark;
          return;
        }
        Ok(Some(Token::Word(word))) => {
          self.in_moves = true;
          if RESULTS.contains(&without_number(word)) {
            return;
          }
        }
        // More that is wrong with a game already refused adds nothing.
        Ok(Some(Token::Tag { .. })) | Err(_) => {}
      }
    }
  }
}

impl Iterator for PgnReader<'_> {
  type Item = Result<PgnGame, PgnError>;

  fn next(&mut self) -> Option<Result<PgnGame, PgnError>> {
    match self.game() {
      Ok(game) => game.map(Ok),
      Err(refused) => {
        self.skip_game();
        Some(Err(refused))
      }
    }
  }
}

/// The start of ordinary chess, which is where a game with no `FEN` tag starts.
fn standard() -> Position {
  Position::start(ScharnaglId::STANDARD)
}

/// A word with the move number in front of it taken off: `12`, `12.`, `12...` and `...` leave
/// nothing, and `12.e4` leaves `e4`. A number is digits, dots, or digits and then dots. What
/// begins with digits and goes on with anything but a dot is left whole, which is what keeps
/// `1-0` a result and `0-0` a castle.
fn without_number(word: &str) -> &str {
  let after_digits = word.trim_start_matches(|digit: char| digit.is_ascii_digit());
  let after_dots = after_digits.trim_start_matches('.');
  if after_dots.is_empty() || after_dots.len() < after_digits.len() {
    after_dots
  } else {
    word
  }
}

/// Plays the next move of a game being read.
fn play(game: &mut Game, san: &str, line: usize) -> Result<(), PgnError> {
  let ply = game.ply() + 1;
  if game.status() != Status::Ongoing {
    return Err(PgnError::AfterTheEnd {
      line,
      ply,
      san: san.to_owned(),
    });
  }
  let mv = game
    .position()
    .parse_san(san)
    .map_err(|source| PgnError::Move { line, ply, source })?;
  // The move was read as one of the position's legal moves, and the game is not over.
  game.play(mv).map(|_| ()).map_err(|_| PgnError::Move {
    line,
    ply,
    source: SanError::Illegal(san.to_owned()),
  })
}

#[cfg(test)]
mod private_tests;
#[cfg(test)]
mod tests;
