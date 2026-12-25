//! A stand-in for an engine, for tests of what holds one.
//!
//! It is a program that is talked to in lines, as an engine is, and everything it writes was
//! written by Stockfish once: it is read from the recorded conversations in
//! `chessdown-node/__test__/fixtures/stockfish.txt`. No engine is run.
//!
//! - `stand-in-engine replay <conversation>` has a recorded conversation again. Each line it
//!   is sent has to be the next line the recording says was sent, to the letter, or it says
//!   what came and ends with 3.
//! - `stand-in-engine silent` reads, and never writes.
//! - `stand-in-engine dies` greets as Stockfish does, says when it is ready, and ends with 7
//!   when told to search.
//! - `stand-in-engine waits` greets, says when it is ready, and searches until it is told to
//!   stop. A search to a depth ends by itself.
//! - `stand-in-engine stubborn` says nothing, and does not end when it is no longer written
//!   to, as a program that has hung does not.

use std::io::{self, BufRead, Write};
use std::process::exit;

const RECORDED: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/../chessdown-node/__test__/fixtures/stockfish.txt"
);

/// The lines of one recorded conversation, each with the mark it begins with.
fn conversation(named: &str) -> Vec<(char, String)> {
  let recorded = std::fs::read_to_string(RECORDED).expect(RECORDED);
  recorded
    .lines()
    .skip_while(|line| *line != format!("conversation\t{named}"))
    .skip(1)
    .take_while(|line| !line.starts_with("conversation\t"))
    .filter_map(|line| {
      let mut rest = line.chars();
      let mark = rest.next().filter(|mark| "<>!".contains(*mark))?;
      Some((mark, rest.as_str().trim().to_owned()))
    })
    .collect()
}

/// Writes a line, and hands it over at once: an engine's caller reads as it is written.
fn say(line: &str) {
  let mut out = io::stdout().lock();
  // A caller that has gone is no caller to write to, and the program ends with its pipe.
  if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
    exit(0);
  }
}

fn main() {
  let arguments: Vec<String> = std::env::args().skip(1).collect();
  let mode = arguments.first().map(String::as_str).unwrap_or_default();
  let mut sent = io::stdin().lock().lines().map_while(Result::ok);

  if mode == "replay" {
    let name = arguments.get(1).map(String::as_str).unwrap_or_default();
    for (mark, text) in conversation(name) {
      if mark == '<' {
        say(&text);
      }
      if mark != '>' {
        continue;
      }
      let came = sent.next();
      if came.as_deref() != Some(text.as_str()) {
        eprintln!("sent {came:?} where the recording has {text:?}");
        exit(3);
      }
    }
    // Whatever comes after the recording ends is waited out: `quit`, or the pipe closing.
    sent.take_while(|line| line != "quit").for_each(drop);
    return;
  }

  // What Stockfish wrote when it was greeted, up to `uciok`.
  let greeting: Vec<String> = conversation("handshake")
    .into_iter()
    .filter(|(mark, _)| *mark == '<')
    .map(|(_, text)| text)
    .collect();
  let named = greeting.iter().position(|line| line == "uciok");
  let greeting = greeting.get(..=named.unwrap_or(0)).unwrap_or_default();
  let best = "bestmove h2h4 ponder h7h5";
  if mode == "stubborn" {
    sent.for_each(drop);
    loop {
      std::thread::sleep(std::time::Duration::from_secs(60));
    }
  }
  for line in sent {
    if mode == "silent" {
      continue;
    }
    match line.as_str() {
      "uci" => greeting.iter().for_each(|line| say(line)),
      "isready" => say("readyok"),
      "quit" => return,
      "stop" => say(best),
      go if go.starts_with("go ") => {
        if mode == "dies" {
          exit(7);
        }
        // As Stockfish wrote it of start 425 after two moves.
        say(
          "info depth 1 seldepth 2 multipv 1 score cp 79 nodes 22 nps 11000 hashfull 0 time 2 pv \
           h2h4",
        );
        if go.contains(" depth ") {
          say(best);
        }
      }
      _ => {}
    }
  }
}
