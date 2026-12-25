//! What holds an engine, held to a stand-in for one.
//!
//! `stand-in-engine` is a program that is talked to in lines, as an engine is. It writes what
//! Stockfish wrote in the recorded conversations and ends if it is sent a line the recording
//! does not have next. So these run everywhere and run no engine.

use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chessdown::{
  Answer, EngineOptions, Failure, Game, Limit, OptionError, Request, Session, SessionOutput,
};
use chessdown_engine::{Engine, EngineEvent, EngineSettings, command};

const RECORDED: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/../chessdown-node/__test__/fixtures/stockfish.txt"
);

/// Start 425, which the stand-in's own lines are about.
const START: &str = "rnqbbnkr/pppppppp/8/8/8/8/PPPPPPPP/RNQBBNKR w HAha - 0 1";

/// As long as anything here waits for the stand-in: far longer than it takes.
const PATIENCE: Duration = Duration::from_secs(20);

/// The stand-in, doing one of the things it does.
fn stand_in(how: &[&str]) -> EngineSettings {
  EngineSettings::new(
    env!("CARGO_BIN_EXE_stand-in-engine"),
    how.iter().map(|word| (*word).to_owned()).collect(),
  )
}

/// A game from a FEN with moves played.
fn game(fen: &str, moves: &str) -> Game {
  let mut game = Game::new(fen.parse().expect(fen));
  for text in moves.split_whitespace() {
    game.play(text.parse().expect(text)).expect(text);
  }
  game
}

/// What is asked about the position a game has reached, to this limit, of an engine as it
/// starts.
fn request<'a>(game: &'a Game, limit: Limit) -> Request<'a> {
  Request {
    game_id: "one",
    game,
    ply: None,
    limit,
    options: EngineOptions::default(),
    fresh: false,
  }
}

fn depth(plies: u32) -> Limit {
  Limit::new(Some(plies), None, None).expect("a limit")
}

fn for_a_minute() -> Limit {
  Limit::new(None, None, Some(60_000)).expect("a limit")
}

/// An engine, and everything it says of itself as it says it.
fn engine(settings: EngineSettings) -> (Engine, Receiver<EngineEvent>) {
  let (said, heard) = mpsc::channel();
  let engine = Engine::start(settings, move |event| {
    // Nobody may be listening by the time an engine is dropped.
    let _ = said.send(event);
  });
  (engine, heard)
}

/// Asks, and gives the request's number with everything that is said of the request.
fn ask(engine: &Engine, request: Request<'_>) -> (chessdown::RequestId, Receiver<SessionOutput>) {
  let (said, heard) = mpsc::channel();
  let id = engine
    .ask(request, move |told| {
      let _ = said.send(told);
    })
    .expect("a position the game has");
  (id, heard)
}

/// Everything said of a request up to its answer, and the answer.
fn answered(heard: &Receiver<SessionOutput>) -> (Vec<SessionOutput>, Answer) {
  let mut told = Vec::new();
  loop {
    let next = heard.recv_timeout(PATIENCE).expect("an answer in time");
    told.push(next.clone());
    if let SessionOutput::Answered { answer, .. } = next {
      return (told, answer);
    }
  }
}

fn gone(reason: &str) -> Answer {
  Answer::Failed(Failure::Gone(reason.to_owned()))
}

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

/// One `ask` of a recorded conversation, as its line has it. The top of the recordings'
/// file says what each field is.
struct Asking {
  game_id: String,
  game: Game,
  ply: Option<usize>,
  limit: Limit,
  options: EngineOptions,
  fresh: bool,
}

impl Asking {
  fn read(did: &str) -> Asking {
    let fields: BTreeMap<&str, &str> = did
      .split('\t')
      .filter_map(|field| field.split_once('='))
      .collect();
    let number = |name: &str| {
      fields
        .get(name)
        .map(|value| value.parse::<u64>().expect(name))
    };
    let small = |number: u64| u32::try_from(number).expect("a small number");
    Asking {
      game_id: fields["game"].to_owned(),
      game: game(
        fields["fen"],
        fields.get("moves").copied().unwrap_or_default(),
      ),
      ply: number("ply").map(|ply| usize::try_from(ply).expect("a ply")),
      limit: Limit::new(
        number("depth").map(small),
        number("nodes"),
        number("movetime"),
      )
      .expect("a limit"),
      options: EngineOptions {
        wdl: fields.get("wdl") == Some(&"true"),
        lines: number("lines").map_or(1, small),
        ..EngineOptions::default()
      },
      fresh: fields.get("fresh") == Some(&"true"),
    }
  }

  fn request(&self) -> Request<'_> {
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

#[test]
fn an_engine_at_the_end_of_a_pipe_is_told_what_the_recording_says_and_tells_its_caller_the_same() {
  for name in ["a-session", "a-session-with-several-limits"] {
    let lines = conversation(name);
    // What a session with no engine tells a caller when it is handed the recording's own
    // lines: the core holds that to the recording line for line.
    let mut session = Session::new();
    let mut expected = Vec::new();
    for (mark, text) in &lines {
      let outputs = match (mark, text.split('\t').next()) {
        ('!', Some("start")) => session.start(),
        ('!', Some("ask")) => {
          session
            .ask(Asking::read(text).request())
            .expect("a position the game has")
            .1
        }
        ('<', _) => session.read(text),
        _ => Vec::new(),
      };
      expected.extend(outputs.into_iter().filter(|output| {
        matches!(
          output,
          SessionOutput::Progress { .. } | SessionOutput::Answered { .. }
        )
      }));
    }
    assert!(expected.len() > 20, "{name}");

    // The same requests, one after another, of the stand-in. It ends if it is sent
    // anything but what the recording has, and then nothing is found.
    let (engine, _) = engine(stand_in(&["replay", name]));
    let mut told = Vec::new();
    for (_, did) in lines
      .iter()
      .filter(|(mark, text)| *mark == '!' && text.starts_with("ask\t"))
    {
      let asking = Asking::read(did);
      let (_, heard) = ask(&engine, asking.request());
      told.extend(answered(&heard).0);
    }
    assert_eq!(told, expected, "{name}");
    engine.close();
  }
}

#[test]
fn an_engine_says_who_it_is_and_what_it_can_be_set_to() {
  let (engine, events) = engine(stand_in(&["waits"]));
  let event = events.recv_timeout(PATIENCE).expect("a name in time");
  let EngineEvent::Named {
    name,
    author,
    options,
  } = event
  else {
    panic!("{event:?}")
  };
  assert_eq!(name.as_deref(), Some("Stockfish 19 WASM"));
  assert_eq!(
    author.as_deref(),
    Some("the Stockfish developers (see AUTHORS file)")
  );
  assert_eq!(options.len(), 13);
  // And from then on it can be asked what fits it.
  assert_eq!(engine.fit(&EngineOptions::default()), Ok(()));
  assert_eq!(
    engine.fit(&EngineOptions {
      threads: 64,
      ..EngineOptions::default()
    }),
    Err(OptionError::OutOfRange {
      option: "Threads".to_owned(),
      value: 64,
      min: Some(1),
      max: Some(1),
    })
  );
  engine.close();
}

#[test]
fn a_request_taken_back_is_answered_at_once_and_the_engine_goes_on() {
  let game = game(START, "f1g3 f8g6");
  let (engine, _) = engine(stand_in(&["waits"]));
  // A search for a minute, which the stand-in never ends by itself.
  let (first, heard) = ask(&engine, request(&game, for_a_minute()));
  let line = heard.recv_timeout(PATIENCE).expect("a line of the search");
  assert!(
    matches!(line, SessionOutput::Progress { request, .. } if request == first),
    "{line:?}"
  );
  engine.cancel(first);
  assert_eq!(answered(&heard).1, Answer::Cancelled);
  // The search was stopped and waited out, and the engine answers the next request.
  let (_, heard) = ask(&engine, request(&game, depth(1)));
  let (_, answer) = answered(&heard);
  let Answer::Found {
    engine: by,
    analysis,
  } = answer
  else {
    panic!("{answer:?}")
  };
  assert_eq!(by.as_deref(), Some("Stockfish 19 WASM"));
  assert_eq!(analysis.best.map(|best| best.san), Some("h4".to_owned()));
  engine.close();
}

#[test]
fn a_position_the_game_does_not_have_is_no_request_and_a_game_that_is_over_needs_no_engine() {
  let game = game(START, "f1g3 f8g6");
  let (engine, _) = engine(stand_in(&["waits"]));
  let beyond = Request {
    ply: Some(9),
    ..request(&game, depth(1))
  };
  assert!(engine.ask(beyond, |_| {}).is_none());
  // Black is mated: answered there and then, with the engine not asked.
  let over = self::game("R5k1/5ppp/8/8/8/8/8/4K3 b - - 1 1", "");
  let (_, heard) = ask(&engine, request(&over, depth(6)));
  assert!(matches!(answered(&heard).1, Answer::Over { .. }));
  engine.close();
}

#[test]
fn an_engine_that_ends_fails_what_waits_and_what_is_asked_after() {
  let game = game(START, "f1g3 f8g6");
  let (engine, events) = engine(stand_in(&["dies"]));
  let (_, heard) = ask(&engine, request(&game, depth(6)));
  assert_eq!(answered(&heard).1, gone("the engine ended with code 7"));
  // It says so of itself too, once, after its name.
  let said: Vec<EngineEvent> = events.try_iter().collect();
  assert!(
    matches!(said.first(), Some(EngineEvent::Named { .. })),
    "{said:?}"
  );
  assert_eq!(
    said.last(),
    Some(&EngineEvent::Gone(
      "the engine ended with code 7".to_owned()
    ))
  );
  assert_eq!(
    engine.gone().as_deref(),
    Some("the engine ended with code 7")
  );
  let (_, heard) = ask(&engine, request(&game, depth(6)));
  assert_eq!(answered(&heard).1, gone("the engine ended with code 7"));
  engine.close();
}

#[test]
fn a_program_that_is_not_there_is_an_engine_that_is_gone() {
  let game = game(START, "");
  let (engine, events) = engine(EngineSettings::new("/no/such/engine", Vec::new()));
  let event = events.recv_timeout(PATIENCE).expect("word of it in time");
  let EngineEvent::Gone(reason) = event else {
    panic!("{event:?}")
  };
  assert!(
    reason.starts_with("the engine could not be started: "),
    "{reason}"
  );
  let (_, heard) = ask(&engine, request(&game, depth(6)));
  assert_eq!(answered(&heard).1, gone(&reason));
  engine.close();
}

#[test]
fn an_engine_that_says_nothing_is_not_waited_on_for_ever() {
  // One that never says who it is.
  let mut mute = stand_in(&["silent"]);
  mute.greeting_timeout = Duration::from_millis(100);
  let (engine, events) = engine(mute);
  assert_eq!(
    events.recv_timeout(PATIENCE),
    Ok(EngineEvent::Gone(
      "the engine did not say who it is within 100 ms".to_owned()
    ))
  );
  engine.close();

  // And one that stops writing with an answer owed.
  let game = game(START, "f1g3 f8g6");
  let mut stalls = stand_in(&["waits"]);
  stalls.silence_timeout = Some(Duration::from_millis(150));
  let (engine, _) = self::engine(stalls.clone());
  let (_, heard) = ask(&engine, request(&game, for_a_minute()));
  assert_eq!(
    answered(&heard).1,
    gone("the engine wrote nothing for 150 ms")
  );
  engine.close();

  // An engine nothing is owed by may be as quiet as it likes, for as long as it likes:
  // before it is asked anything, and again once it has answered.
  let (engine, events) = self::engine(stalls);
  assert!(matches!(
    events.recv_timeout(PATIENCE),
    Ok(EngineEvent::Named { .. })
  ));
  for _ in 0..2 {
    std::thread::sleep(Duration::from_millis(450));
    assert_eq!(engine.gone(), None);
    let (_, heard) = ask(&engine, request(&game, depth(1)));
    assert!(matches!(answered(&heard).1, Answer::Found { .. }));
  }
  engine.close();
}

#[test]
fn an_engine_that_has_said_who_it_is_is_no_longer_timed_for_it() {
  let game = game(START, "f1g3 f8g6");
  let mut prompt = stand_in(&["waits"]);
  prompt.greeting_timeout = Duration::from_millis(400);
  let (engine, events) = engine(prompt);
  assert!(matches!(
    events.recv_timeout(PATIENCE),
    Ok(EngineEvent::Named { .. })
  ));
  // Long after it had to have said so, it is still there to be asked.
  std::thread::sleep(Duration::from_millis(700));
  assert_eq!(engine.gone(), None);
  let (_, heard) = ask(&engine, request(&game, depth(1)));
  assert!(matches!(answered(&heard).1, Answer::Found { .. }));
  engine.close();
}

#[test]
fn a_program_that_will_not_end_is_ended() {
  // One that says nothing and stays, whatever becomes of its pipe.
  let mut hung = stand_in(&["stubborn"]);
  hung.greeting_timeout = Duration::from_millis(100);
  let (engine, events) = engine(hung);
  assert_eq!(
    events.recv_timeout(PATIENCE),
    Ok(EngineEvent::Gone(
      "the engine did not say who it is within 100 ms".to_owned()
    ))
  );
  // Closing waits for the program to have ended, and it has been made to.
  let (closed, waited) = mpsc::channel();
  std::thread::spawn(move || {
    engine.close();
    let _ = closed.send(());
  });
  assert!(waited.recv_timeout(PATIENCE).is_ok(), "it is still running");
}

#[test]
fn an_engine_that_is_closed_has_ended_and_says_so_after() {
  let game = game(START, "f1g3 f8g6");
  let (engine, events) = engine(stand_in(&["waits"]));
  let (_, waiting) = ask(&engine, request(&game, for_a_minute()));
  let began = Instant::now();
  engine.close();
  // Closing waits for the program to end, and it ends at once.
  assert!(began.elapsed() < Duration::from_secs(5));
  assert_eq!(answered(&waiting).1, gone("the engine was closed"));
  assert_eq!(
    events.try_iter().last(),
    Some(EngineEvent::Gone("the engine was closed".to_owned()))
  );
  let (_, heard) = ask(&engine, request(&game, depth(1)));
  assert_eq!(answered(&heard).1, gone("the engine was closed"));
  // Closed twice, it is closed.
  engine.close();
}

#[test]
fn everything_said_of_a_request_is_said_in_order_from_whatever_thread_asks() {
  // Several callers at once, each asking and waiting: every request is answered, and to
  // the caller that asked it.
  let (engine, _) = engine(stand_in(&["waits"]));
  let engine = Arc::new(engine);
  let seen = Arc::new(Mutex::new(Vec::new()));
  let callers: Vec<_> = (0..6)
    .map(|_| {
      let (engine, seen) = (Arc::clone(&engine), Arc::clone(&seen));
      std::thread::spawn(move || {
        let game = game(START, "f1g3 f8g6");
        let (id, heard) = ask(&engine, request(&game, depth(1)));
        let (told, answer) = answered(&heard);
        assert!(matches!(answer, Answer::Found { .. }), "{answer:?}");
        for said in told {
          let (SessionOutput::Progress { request, .. } | SessionOutput::Answered { request, .. }) =
            said
          else {
            panic!("{said:?}")
          };
          assert_eq!(request, id);
        }
        seen.lock().expect("no caller panicked").push(id);
      })
    })
    .collect();
  for caller in callers {
    caller.join().expect("a caller that did not panic");
  }
  let mut seen = seen.lock().expect("no caller panicked").clone();
  seen.sort();
  seen.dedup();
  assert_eq!(seen.len(), 6);
  engine.close();
}

#[test]
fn the_engine_to_run_is_found_where_the_host_says_it_is() {
  // A file of JavaScript, which is how Stockfish built as WebAssembly comes, is run with
  // Node.
  for file in [
    "/opt/stockfish/stockfish-19-single.js",
    "./engine.mjs",
    "engine.cjs",
  ] {
    assert_eq!(
      command(Some(file), "/usr/bin/node"),
      ("/usr/bin/node".to_owned(), vec![file.to_owned()])
    );
  }
  assert_eq!(
    command(Some("/usr/local/bin/stockfish"), "/usr/bin/node"),
    ("/usr/local/bin/stockfish".to_owned(), Vec::new())
  );
  // With nothing said, the one the path finds.
  for nothing in [None, Some("")] {
    assert_eq!(
      command(nothing, "/usr/bin/node"),
      ("stockfish".to_owned(), Vec::new())
    );
  }
}
