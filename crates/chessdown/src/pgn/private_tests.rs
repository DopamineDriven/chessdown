//! Real games, read from a folder that is not in the repository.
//!
//! Whoever has games puts them in `chessdown-node/__test__/fixtures/private/`, which git
//! ignores: `chesscom/` holds PGN files as chess.com's API writes them, and `app/` holds games
//! copied out of its app. With no games there these tests say so and pass. They print counts
//! and never a name or a move.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use super::*;
use crate::game::DrawReason;

const PRIVATE: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/../chessdown-node/__test__/fixtures/private"
);

/// The PGN files in one folder of the private games, in the order of their names. There are
/// none when the folder is not there.
fn pgn_files(folder: &str) -> Vec<PathBuf> {
  let Ok(entries) = fs::read_dir(format!("{PRIVATE}/{folder}")) else {
    return Vec::new();
  };
  let mut files: Vec<PathBuf> = entries
    .map(|entry| entry.expect("an entry of the folder").path())
    .filter(|path| path.extension().is_some_and(|extension| extension == "pgn"))
    .collect();
  files.sort();
  files
}

/// The moves of each game in a file, as the file writes them. This reads the text its own
/// plain way, so that it is the file's notation our own is held against, and not the reader's
/// account of it. It knows only what chess.com writes: a game's moves on lines that do not
/// begin a tag, each comment closed on the line it opens on, and no side lines.
fn written_moves(text: &str) -> Vec<Vec<String>> {
  let mut games: Vec<Vec<String>> = Vec::new();
  let mut in_tags = false;
  for line in text.lines() {
    if line.starts_with('[') {
      if !in_tags {
        games.push(Vec::new());
      }
      in_tags = true;
    } else if !line.trim().is_empty() {
      in_tags = false;
      let mut in_comment = false;
      let bare: String = line
        .chars()
        .filter(|next| {
          let comment = in_comment || *next == '{';
          in_comment = comment && *next != '}';
          !comment
        })
        .collect();
      let moves = bare
        .split_whitespace()
        .filter(|word| !word.ends_with('.') && !word.starts_with('$') && !RESULTS.contains(word))
        .map(str::to_owned);
      match games.last_mut() {
        Some(game) => game.extend(moves),
        None => games.push(moves.collect()),
      }
    }
  }
  games
}

/// How chess.com says a game ended, without the name it puts in front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Ending {
  Checkmate,
  Stalemate,
  Repetition,
  InsufficientMaterial,
  /// A side ran out of time against one that could not have mated it.
  TimeoutAgainstInsufficientMaterial,
  Resignation,
  Time,
  Abandoned,
  Agreement,
  /// No `Termination` tag: the game was aborted.
  NotSaid,
}

impl Ending {
  fn of(termination: Option<&str>) -> Ending {
    let Some(said) = termination else {
      return Ending::NotSaid;
    };
    // The longer wording first, since the shorter one ends it.
    [
      (
        "timeout vs insufficient material",
        Ending::TimeoutAgainstInsufficientMaterial,
      ),
      ("won by checkmate", Ending::Checkmate),
      ("drawn by stalemate", Ending::Stalemate),
      ("drawn by repetition", Ending::Repetition),
      (
        "drawn by insufficient material",
        Ending::InsufficientMaterial,
      ),
      ("won by resignation", Ending::Resignation),
      ("won on time", Ending::Time),
      ("game abandoned", Ending::Abandoned),
      ("drawn by agreement", Ending::Agreement),
    ]
    .into_iter()
    .find(|(wording, _)| said.ends_with(wording))
    .map(|(_, ending)| ending)
    .expect("a way of ending that chess.com has a wording for")
  }
}

/// What is wrong with how a game ended on our board, given how chess.com says it ended.
fn ending_disagrees(read: &PgnGame) -> Option<String> {
  let status = read.game.status();
  let times = read.game.live().repetitions;
  let ending = Ending::of(read.tag("Termination"));
  let agrees = match ending {
    Ending::Checkmate => {
      let winner = match read.tag("Result") {
        Some("1-0") => Color::White,
        Some("0-1") => Color::Black,
        other => return Some(format!("a mate with the result {other:?}")),
      };
      status == Status::Checkmate { winner }
    }
    Ending::Stalemate => status == Status::Draw(DrawReason::Stalemate),
    // chess.com ends a game itself when a position stands for the third time. Here that ends
    // nothing, and the count is what an app would offer a draw on.
    Ending::Repetition => status == Status::Ongoing && times == 3,
    Ending::InsufficientMaterial => status == Status::Draw(DrawReason::InsufficientMaterial),
    // The side that ran out of time still had the pieces to mate, so the board is undecided.
    Ending::TimeoutAgainstInsufficientMaterial
    | Ending::Resignation
    | Ending::Time
    | Ending::Abandoned
    | Ending::Agreement
    | Ending::NotSaid => status == Status::Ongoing,
  };
  (!agrees)
    .then(|| format!("{ending:?} is {status:?} here, the position having stood {times} times"))
}

/// Run with `cargo test --release -- --ignored`.
#[test]
#[ignore = "replays every game there is, which wants an optimized build"]
fn every_game_from_chess_com_replays_to_the_position_and_the_ending_it_gives() {
  let files = pgn_files("chesscom");
  if files.is_empty() {
    println!("no games in {PRIVATE}/chesscom: nothing was checked");
    return;
  }
  let (mut games, mut moves) = (0_usize, 0_usize);
  let mut endings: BTreeMap<(Ending, String), usize> = BTreeMap::new();
  let mut wrong: Vec<String> = Vec::new();
  for file in files {
    let name = file
      .file_name()
      .expect("a file name")
      .to_string_lossy()
      .into_owned();
    let text = fs::read_to_string(&file).expect("a file that can be read");
    let written = written_moves(&text);
    let read: Vec<Result<PgnGame, PgnError>> = PgnReader::new(&text).collect();
    assert_eq!(read.len(), written.len(), "the games in {name}");
    for (index, (read, written)) in read.into_iter().zip(written).enumerate() {
      let game = index + 1;
      let read = match read {
        Ok(read) => read,
        Err(refused) => {
          wrong.push(format!("{name} game {game}: {refused}"));
          continue;
        }
      };
      games += 1;
      moves += read.game.ply();

      // Every move is written as the file writes it.
      let ours: Vec<&str> = read
        .game
        .moves()
        .iter()
        .map(|played| played.san.as_str())
        .collect();
      if ours != written {
        let ply = ours
          .iter()
          .zip(&written)
          .take_while(|(ours, theirs)| ours == theirs)
          .count()
          + 1;
        wrong.push(format!(
          "{name} game {game}: move {ply} is written another way"
        ));
      }

      // The game ends on the position the file says it reached. The halfmove clock is left
      // out: chess.com starts it again at every castle, which no rule does.
      let reached = read
        .tag("CurrentPosition")
        .map(|fen| fen.parse::<Position>());
      let position = read.game.position();
      match reached {
        Some(Ok(reached))
          if reached.same_position(position)
            && reached.fullmove_number() == position.fullmove_number() => {}
        Some(Ok(reached)) => wrong.push(format!(
          "{name} game {game}: ends on {position:?} and the file says {reached:?}"
        )),
        Some(Err(refused)) => wrong.push(format!("{name} game {game}: CurrentPosition: {refused}")),
        None => wrong.push(format!("{name} game {game}: no CurrentPosition")),
      }

      if let Some(disagrees) = ending_disagrees(&read) {
        wrong.push(format!("{name} game {game}: {disagrees}"));
      }
      let ending = Ending::of(read.tag("Termination"));
      *endings
        .entry((ending, format!("{:?}", read.game.status())))
        .or_default() += 1;
    }
  }
  println!("{games} games and {moves} moves read from {PRIVATE}/chesscom");
  for ((ending, status), count) in &endings {
    println!("{count:>6}  {ending:?}: {status}");
  }
  assert!(
    wrong.is_empty(),
    "{} things wrong, of which the first:\n{}",
    wrong.len(),
    wrong
      .iter()
      .take(40)
      .cloned()
      .collect::<Vec<String>>()
      .join("\n")
  );
}

#[test]
fn every_game_copied_from_the_app_replays_to_the_moves_and_the_position_noted_for_it() {
  let (Ok(text), Ok(expected)) = (
    fs::read_to_string(format!("{PRIVATE}/app/pasted.pgn")),
    fs::read_to_string(format!("{PRIVATE}/app/expected.tsv")),
  ) else {
    println!("no games in {PRIVATE}/app: nothing was checked");
    return;
  };
  let written = written_moves(&text);
  let read: Vec<PgnGame> = PgnReader::new(&text)
    .enumerate()
    .map(|(index, read)| read.unwrap_or_else(|refused| panic!("game {}: {refused}", index + 1)))
    .collect();
  // One line for each game after the line of headings: its number, the number of its start,
  // how many moves it has, where its last position came from, that position, and its moves as
  // an engine writes them.
  let expected: Vec<Vec<&str>> = expected
    .lines()
    .skip(1)
    .filter(|line| !line.trim().is_empty())
    .map(|line| line.split('\t').collect())
    .collect();
  assert_eq!(read.len(), expected.len());
  assert_eq!(read.len(), written.len());
  for (index, ((read, fields), written)) in read.iter().zip(&expected).zip(&written).enumerate() {
    let game = index + 1;
    let [_, start_id, plies, _, final_fen, uci] = fields.as_slice() else {
      panic!(
        "game {game}: six fields are expected and there are {}",
        fields.len()
      );
    };
    assert_eq!(
      read.game.start_id().map(|id| id.to_string()).as_deref(),
      Some(*start_id),
      "the start of game {game}"
    );
    assert_eq!(
      read.game.ply().to_string(),
      *plies,
      "the length of game {game}"
    );
    let ours: Vec<String> = read
      .game
      .moves()
      .iter()
      .map(|played| played.mv.to_string())
      .collect();
    assert_eq!(ours.join(" "), *uci, "the moves of game {game}");
    let sans: Vec<&str> = read
      .game
      .moves()
      .iter()
      .map(|played| played.san.as_str())
      .collect();
    assert_eq!(&sans, written, "the notation of game {game}");
    assert_eq!(
      *read.game.position(),
      final_fen.parse().expect("a position"),
      "the end of game {game}"
    );
  }
  println!("{} games read from {PRIVATE}/app", read.len());
}
