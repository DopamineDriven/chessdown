//! What the tests of several modules share: squares and sets of squares written by name.

use std::collections::BTreeMap;

use crate::bitboard::Bitboard;
use crate::game::Game;
use crate::session::Request;
use crate::square::Square;
use crate::uci::{EngineOptions, Limit};

/// The square a name stands for. A test that misspells one fails with the name.
pub(crate) fn at(name: &str) -> Square {
  name.parse().expect(name)
}

pub(crate) fn squares<const N: usize>(names: [&str; N]) -> [Square; N] {
  names.map(at)
}

pub(crate) fn set<const N: usize>(names: [&str; N]) -> Bitboard {
  squares(names)
    .into_iter()
    .fold(Bitboard::EMPTY, Bitboard::with)
}

/// Conversations recorded from Stockfish 19. The file's own first lines say how.
const RECORDED: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/../chessdown-node/__test__/fixtures/stockfish.txt"
);

/// One line of a recorded conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Line {
  /// What the caller did, in the conversations that say: `start`, `ask`, `cancel`, `gone`.
  Did(String),
  /// A line sent to the engine.
  Sent(String),
  /// A line the engine wrote.
  Wrote(String),
}

/// The recorded conversations in the file's order: the name of each, and its lines.
pub(crate) fn conversations() -> Vec<(String, Vec<Line>)> {
  let mut conversations: Vec<(String, Vec<Line>)> = Vec::new();
  for line in std::fs::read_to_string(RECORDED).expect(RECORDED).lines() {
    if let Some(name) = line.strip_prefix("conversation\t") {
      conversations.push((name.to_owned(), Vec::new()));
      continue;
    }
    let mut rest = line.chars();
    let kind: fn(String) -> Line = match rest.next() {
      Some('!') => Line::Did,
      Some('>') => Line::Sent,
      Some('<') => Line::Wrote,
      // The file's own words about itself, and the empty lines between conversations.
      _ => continue,
    };
    let (_, lines) = conversations
      .last_mut()
      .expect("a conversation's name first");
    lines.push(kind(rest.as_str().trim().to_owned()));
  }
  conversations
}

/// One line that went between a caller and the engine, and which way it went.
pub(crate) struct Said {
  /// Whether the line was sent to the engine. Otherwise the engine wrote it.
  pub(crate) sent: bool,
  pub(crate) text: String,
}

/// The recorded conversations as what went to the engine and what came from it. What the
/// caller did is left out.
pub(crate) fn recorded() -> Vec<(String, Vec<Said>)> {
  conversations()
    .into_iter()
    .map(|(name, lines)| {
      let said = lines
        .into_iter()
        .filter_map(|line| match line {
          Line::Did(_) => None,
          Line::Sent(text) => Some(Said { sent: true, text }),
          Line::Wrote(text) => Some(Said { sent: false, text }),
        })
        .collect();
      (name, said)
    })
    .collect()
}

/// The lines sent to the engine in one recorded conversation, in order.
pub(crate) fn sent(conversation: &str) -> Vec<String> {
  recorded()
    .into_iter()
    .find(|(name, _)| name == conversation)
    .unwrap_or_else(|| panic!("no conversation is named {conversation}"))
    .1
    .into_iter()
    .filter(|said| said.sent)
    .map(|said| said.text)
    .collect()
}

/// The fields of something a caller did in a recording: the first word, and then each
/// `name=value`.
pub(crate) fn fields(did: &str) -> (&str, BTreeMap<&str, &str>) {
  let mut parts = did.split('\t');
  let verb = parts.next().unwrap_or_default();
  (
    verb,
    parts.filter_map(|field| field.split_once('=')).collect(),
  )
}

/// One `ask` of a recorded conversation, as a session is to be asked it. The top of the
/// recordings' file says what each field is.
pub(crate) struct ScriptedAsk {
  pub(crate) game_id: String,
  pub(crate) game: Game,
  pub(crate) ply: Option<usize>,
  pub(crate) limit: Limit,
  pub(crate) options: EngineOptions,
  pub(crate) fresh: bool,
}

impl ScriptedAsk {
  pub(crate) fn read(fields: &BTreeMap<&str, &str>) -> ScriptedAsk {
    let number = |name: &str| {
      fields
        .get(name)
        .map(|value| value.parse::<u64>().expect(name))
    };
    let small = |number: u64| u32::try_from(number).expect("a small number");
    let mut game = Game::new(fields["fen"].parse().expect("a position"));
    for text in fields
      .get("moves")
      .copied()
      .unwrap_or_default()
      .split_whitespace()
    {
      game.play(text.parse().expect(text)).expect(text);
    }
    ScriptedAsk {
      game_id: fields["game"].to_owned(),
      game,
      ply: number("ply").map(|ply| usize::try_from(ply).expect("a ply")),
      limit: Limit::new(
        number("depth").map(small),
        number("nodes"),
        number("movetime"),
      )
      .expect("a limit"),
      options: EngineOptions {
        threads: number("threads").map_or(1, small),
        wdl: fields.get("wdl") == Some(&"true"),
        lines: number("lines").map_or(1, small),
        elo: number("elo").map(small),
        tablebases: fields.get("tablebases").map(|path| (*path).to_owned()),
        ..EngineOptions::default()
      },
      fresh: fields.get("fresh") == Some(&"true"),
    }
  }

  pub(crate) fn request(&self) -> Request<'_> {
    Request {
      game_id: &self.game_id,
      game: &self.game,
      ply: self.ply,
      limit: self.limit,
      options: self.options.clone(),
      fresh: self.fresh,
    }
  }
}
