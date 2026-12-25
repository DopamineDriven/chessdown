//! What holds a chess engine.
//!
//! An engine such as Stockfish is a program of its own. It stays running, is told things in
//! lines and answers in lines when it gets to them. `chessdown` knows what to tell one and
//! what its lines mean, in a `Session` that starts no program and reads no pipe. This crate
//! is the other half: [`Engine`] starts the program, reads what it writes on a thread of its
//! own, writes it what the session says to send, and hands a caller what the session found.
//!
//! One position is searched at a time and requests wait their turn, which is the session's
//! doing. Every request is answered once, and to whoever asked it. That an engine is gone is
//! an answer as any other: a program that would not start, one that ended, one that did not
//! say who it is in time, and one that stopped writing with an answer owed all fail what
//! waits and what is asked after.
//!
//! Nothing here is an engine, and nothing here runs anywhere a program cannot be started,
//! which leaves WebAssembly out. There a caller holds its engine some way of its own and
//! has the same conversation with a `Session`.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use chessdown::{
  EngineOptions, OfferedOption, OptionError, Request, RequestId, Session, SessionOutput,
};

/// Which engine to run, and how long to wait on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineSettings {
  /// The program to run.
  pub command: String,
  /// What the program is handed when it is run.
  pub args: Vec<String>,
  /// How long the engine has to say who it is. An engine that takes longer is taken for
  /// gone.
  pub greeting_timeout: Duration,
  /// How long the engine may write nothing while an answer is owed. `None` is as long as
  /// it likes: a deep search can be quiet for a long time, and a limit that has a time in
  /// it ends by itself.
  pub silence_timeout: Option<Duration>,
}

impl EngineSettings {
  /// A program and what it is handed, with twenty seconds to say who it is and no end to
  /// how long it may be quiet.
  pub fn new(command: impl Into<String>, args: Vec<String>) -> EngineSettings {
    EngineSettings {
      command: command.into(),
      args,
      greeting_timeout: Duration::from_secs(20),
      silence_timeout: None,
    }
  }
}

/// The engine to run when a caller names none: the one `named` says, which a host gives in
/// the environment's `CHESSDOWN_ENGINE`, and otherwise `stockfish` wherever the path finds
/// it. A file of JavaScript, which is how Stockfish built as WebAssembly comes, is run with
/// `node`. Gives the program and what it is handed.
pub fn command(named: Option<&str>, node: &str) -> (String, Vec<String>) {
  let program = named
    .filter(|named| !named.is_empty())
    .unwrap_or("stockfish");
  let script = [".js", ".mjs", ".cjs"]
    .iter()
    .any(|ending| program.ends_with(ending));
  if script {
    (node.to_owned(), vec![program.to_owned()])
  } else {
    (program.to_owned(), Vec::new())
  }
}

/// What an engine says of itself, to whoever started it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
  /// The engine has said who it is and what it can be set to, and can be asked. A name or
  /// an author may be missing: an engine need not give them.
  Named {
    name: Option<String>,
    author: Option<String>,
    options: Vec<OfferedOption>,
  },
  /// The engine is gone, and why. It comes once, after the answers of whatever waited, and
  /// nothing comes after it.
  Gone(String),
}

/// Told everything a session says of one request: each line of its search that has a score,
/// and then its answer.
type Hears = Box<dyn FnMut(SessionOutput) + Send>;

/// What the threads of an engine share, which is nearly everything.
struct State {
  session: Session,
  /// Where the engine is written to. Gone once the engine is.
  stdin: Option<ChildStdin>,
  /// The program, until the thread that reads it takes it to wait for its end.
  child: Option<Child>,
  /// Told what the engine says of itself.
  sink: Box<dyn FnMut(EngineEvent) + Send>,
  /// Who hears of each request that has no answer yet.
  hears: HashMap<RequestId, Hears>,
  /// Why the engine is gone, once it is.
  gone: Option<String>,
  /// When the engine has to have said who it is. `None` once it has.
  greeting: Option<(Instant, Duration)>,
  /// How long the engine may be quiet with an answer owed, and when that runs out.
  silence: Option<Duration>,
  quiet_until: Option<Instant>,
}

impl State {
  /// Does what a session answered with, in order.
  fn run(&mut self, outputs: Vec<SessionOutput>) {
    for output in outputs {
      match output {
        SessionOutput::Send(line) => {
          // An engine that has ended cannot be written to. That it ended is told by the
          // thread that reads it.
          if let Some(stdin) = self.stdin.as_mut() {
            let _ = writeln!(stdin, "{line}").and_then(|()| stdin.flush());
          }
        }
        SessionOutput::Named {
          name,
          author,
          options,
        } => {
          self.greeting = None;
          (self.sink)(EngineEvent::Named {
            name,
            author,
            options,
          });
        }
        SessionOutput::Progress { request, .. } => {
          if let Some(hears) = self.hears.get_mut(&request) {
            hears(output);
          }
        }
        SessionOutput::Answered { request, .. } => {
          if let Some(mut hears) = self.hears.remove(&request) {
            hears(output);
          }
        }
      }
    }
    // The engine is waited on for its next line only while an answer is owed.
    self.quiet_until = self
      .silence
      .filter(|_| !self.hears.is_empty() && self.gone.is_none())
      .map(|silence| Instant::now() + silence);
  }

  /// The engine is gone, and this is why. Said twice, the first reason stands.
  fn lose(&mut self, reason: String) {
    if self.gone.is_some() {
      return;
    }
    self.gone = Some(reason.clone());
    self.greeting = None;
    let failed = self.session.gone(&reason);
    self.run(failed);
    (self.sink)(EngineEvent::Gone(reason));
    // With its pipe closed and the program ended, the thread that reads it comes to the
    // end of what it wrote.
    self.stdin = None;
    if let Some(child) = self.child.as_mut() {
      let _ = child.kill();
    }
  }
}

struct Shared {
  state: Mutex<State>,
  /// Wakes the thread that watches the clock when there is something new to watch for.
  changed: Condvar,
}

impl Shared {
  /// The state, to be changed. A thread that panicked while it held this left the state as
  /// whole as the session keeps itself, so it is taken up where it was.
  fn state(&self) -> MutexGuard<'_, State> {
    self.state.lock().unwrap_or_else(PoisonError::into_inner)
  }

  /// Changes the state and has the clock looked at again.
  fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
    let changed = change(&mut self.state());
    self.changed.notify_all();
    changed
  }
}

/// A chess engine run as a program of its own, and talked to for as long as it runs.
///
/// What a caller hands over to be told things is called on a thread of the engine's, with
/// the conversation held still while it runs. So it is to take what it is told and be done:
/// it may not ask the engine anything itself, and what it has to do at length it is to do
/// elsewhere.
pub struct Engine {
  shared: Arc<Shared>,
  /// The threads that read the engine and watch the clock, until the engine is closed.
  threads: Mutex<Vec<JoinHandle<()>>>,
}

impl Engine {
  /// Starts an engine and greets it. `sink` is told who the engine is, once it has said,
  /// and that it is gone, if it goes.
  ///
  /// A program that cannot be started is an engine that is gone: `sink` is told so before
  /// this returns, and every request is answered as failed.
  pub fn start(settings: EngineSettings, sink: impl FnMut(EngineEvent) + Send + 'static) -> Engine {
    let spawned = Command::new(&settings.command)
      .args(&settings.args)
      .stdin(Stdio::piped())
      .stdout(Stdio::piped())
      .stderr(Stdio::null())
      .spawn();
    let (mut child, refused) = match spawned {
      Ok(child) => (Some(child), None),
      Err(refused) => (None, Some(refused)),
    };
    let stdout = child.as_mut().and_then(|child| child.stdout.take());
    let shared = Arc::new(Shared {
      state: Mutex::new(State {
        session: Session::new(),
        stdin: child.as_mut().and_then(|child| child.stdin.take()),
        child,
        sink: Box::new(sink),
        hears: HashMap::new(),
        gone: None,
        greeting: Some((
          Instant::now() + settings.greeting_timeout,
          settings.greeting_timeout,
        )),
        silence: settings.silence_timeout,
        quiet_until: None,
      }),
      changed: Condvar::new(),
    });
    let mut threads = Vec::new();
    match (stdout, refused) {
      (Some(stdout), _) => {
        shared.change(|state| {
          let greeting = state.session.start();
          state.run(greeting);
        });
        let (reading, watching) = (Arc::clone(&shared), Arc::clone(&shared));
        threads.push(std::thread::spawn(move || read(&reading, stdout)));
        threads.push(std::thread::spawn(move || watch(&watching)));
      }
      (None, refused) => {
        let why = refused.map_or("it has nothing to read".to_owned(), |refused| {
          refused.to_string()
        });
        shared.change(|state| state.lose(format!("the engine could not be started: {why}")));
      }
    }
    Engine {
      shared,
      threads: Mutex::new(threads),
    }
  }

  /// Asks what the engine finds in a position of a game, and gives the request's number.
  /// `hears` is told each line of the search that has a score, and then the answer, which
  /// is the last it is told. For a game that is over, an engine that is gone and one that
  /// cannot be set as asked, it is told the answer before this returns.
  ///
  /// `None` when the game has no such position, and then nothing was asked and `hears` is
  /// told nothing.
  pub fn ask(
    &self,
    request: Request<'_>,
    hears: impl FnMut(SessionOutput) + Send + 'static,
  ) -> Option<RequestId> {
    self.shared.change(|state| {
      let (id, outputs) = state.session.ask(request)?;
      state.hears.insert(id, Box::new(hears));
      state.run(outputs);
      Some(id)
    })
  }

  /// Takes a request back. It is answered at once, as cancelled, and a search that was
  /// running for it is told to stop. A request that has its answer already, or that there
  /// never was, is left alone.
  pub fn cancel(&self, request: RequestId) {
    self.shared.change(|state| {
      let outputs = state.session.cancel(request);
      state.run(outputs);
    });
  }

  /// Whether the engine can be set to these options, by what it said it can be set to.
  /// Until it has said, which is when it is named, no options fit.
  pub fn fit(&self, options: &EngineOptions) -> Result<(), OptionError> {
    let state = self.shared.state();
    options.fit(state.session.offered())
  }

  /// Why the engine is gone, if it is.
  pub fn gone(&self) -> Option<String> {
    self.shared.state().gone.clone()
  }

  /// Ends the engine, and waits until its program has ended. Every request that waits, and
  /// every one asked after, is answered as failed. Closed twice, it is closed.
  pub fn close(&self) {
    self.shared.change(|state| {
      // An engine asked to quit ends by itself. It is ended whether it does or not.
      if let Some(stdin) = state.stdin.as_mut() {
        let _ = writeln!(stdin, "quit").and_then(|()| stdin.flush());
      }
      state.lose("the engine was closed".to_owned());
    });
    let threads = std::mem::take(&mut *self.threads.lock().unwrap_or_else(PoisonError::into_inner));
    for thread in threads {
      // A thread that panicked has ended, which is all that is waited for here.
      let _ = thread.join();
    }
  }
}

impl Drop for Engine {
  fn drop(&mut self) {
    self.close();
  }
}

/// Reads the engine for as long as it writes, a line at a time, and then waits for its
/// program to end and says how it did.
fn read(shared: &Shared, stdout: ChildStdout) {
  let mut lines = BufReader::new(stdout);
  let mut line = Vec::new();
  loop {
    line.clear();
    // The end of what it wrote, or a pipe that cannot be read: either way it has no more
    // to say.
    if !matches!(lines.read_until(b'\n', &mut line), Ok(read) if read > 0) {
      break;
    }
    // An engine writes what it likes, and a line that is no text is still a line.
    let text = String::from_utf8_lossy(&line);
    // What an engine that is gone still writes is passed over by the session itself.
    shared.change(|state| {
      let outputs = state.session.read(text.trim_end_matches(['\r', '\n']));
      state.run(outputs);
    });
  }
  // The program is waited for outside the state, which others need while it ends.
  let child = shared.change(|state| state.child.take());
  let ended = child.map(|mut child| child.wait());
  shared.change(|state| {
    state.lose(match ended {
      Some(Ok(status)) => how_it_ended(status),
      _ => "the engine ended".to_owned(),
    });
  });
}

/// How a program ended, in words.
fn how_it_ended(status: ExitStatus) -> String {
  match status.code() {
    Some(code) => format!("the engine ended with code {code}"),
    // On Unix a program ended by a signal has no code.
    None => format!("the engine was ended: {status}"),
  }
}

/// Watches the clock: for an engine that does not say who it is in time, and for one that
/// stops writing with an answer owed.
fn watch(shared: &Shared) {
  let mut state = shared.state();
  while state.gone.is_none() {
    let now = Instant::now();
    if let Some((_, allowed)) = state.greeting.filter(|(until, _)| now >= *until) {
      state.lose(format!(
        "the engine did not say who it is within {} ms",
        allowed.as_millis()
      ));
      break;
    }
    if state.quiet_until.is_some_and(|until| now >= until) {
      let allowed = state.silence.unwrap_or_default();
      state.lose(format!(
        "the engine wrote nothing for {} ms",
        allowed.as_millis()
      ));
      break;
    }
    // Sleeps until the nearer of the two, or until something changes.
    let next = [state.greeting.map(|(until, _)| until), state.quiet_until]
      .into_iter()
      .flatten()
      .min();
    state = match next {
      Some(until) => {
        shared
          .changed
          .wait_timeout(state, until.saturating_duration_since(now))
          .unwrap_or_else(PoisonError::into_inner)
          .0
      }
      None => shared
        .changed
        .wait(state)
        .unwrap_or_else(PoisonError::into_inner),
    };
  }
}
