//! An engine run as a program: what `@d0paminedriven/chessdown-stocked` has and
//! `@d0paminedriven/chessdown` does not.
//!
//! The work is the `chessdown-engine` crate's, which starts the program and reads it on a
//! thread of its own. What is here is how that reaches JavaScript: a promise for the
//! engine's name, a promise for each answer, and a function called with each line of a
//! search as it comes. All of them are settled from the engine's thread, so nothing here
//! holds the thread that asks.
//!
//! Every verb takes the engine as it is and changes nothing a caller can see being changed,
//! so an engine can be asked again while its promises are still out.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use chessdown_engine::EngineEvent;
use napi::bindgen_prelude::{AbortSignal, Error, Function, PromiseRaw, Result, ToNapiValue};
use napi::threadsafe_function::ThreadsafeFunctionCallMode;
use napi::{Env, JsDeferred, JsValue};
use napi_derive::napi;

use crate::engine::{Analysis, Answer, Ask, Asked, EngineOptions, OfferedOption, Unsupported};
use crate::{ChessDown, whole_count};

/// Which engine to run, and how long to wait on it. Everything may be left out.
#[napi(object, object_to_js = false)]
pub struct EngineSettings {
  /// The program to run. Left out, the one `Engine.command()` finds.
  pub command: Option<String>,
  /// What the program is handed when it is run.
  pub args: Option<Vec<String>>,
  /// How long the engine has to say who it is, in milliseconds. Left out, 20 seconds. An
  /// engine that takes longer is taken for gone.
  pub greeting_timeout_ms: Option<f64>,
  /// How long the engine may write nothing while an answer is owed, in milliseconds. Left
  /// out, as long as it likes: a deep search can be quiet for a long time, and a limit that
  /// has a time in it ends by itself.
  pub silence_timeout_ms: Option<f64>,
}

/// A program, and what it is handed when it is run.
#[napi(object, object_from_js = false)]
pub struct EngineCommand {
  pub command: String,
  pub args: Vec<String>,
}

/// The engine has said who it is and what it can be set to. A name or an author is `null`
/// when the engine gave none.
#[napi(object, object_from_js = false, use_nullable = true)]
#[derive(Clone)]
pub struct Named {
  /// What the engine calls itself, with its version.
  pub name: Option<String>,
  pub author: Option<String>,
  /// Everything the engine said it can be set to, in the order it said so.
  pub options: Vec<OfferedOption>,
}

/// How a search stands: one line the engine wrote of it that has a score.
#[napi(object, object_from_js = false)]
pub struct Progress {
  /// The request's number.
  pub request: u32,
  pub asked: Asked,
  /// Which of the engine's lines this is, when it is asked for several. Its best is 1.
  pub rank: u32,
  /// The line, read against the position. It has no best move yet: the engine names the
  /// move it will play when the search ends.
  pub analysis: Analysis,
}

/// The answer to a request, with what the request was asked about.
#[napi(object, object_from_js = false)]
pub struct Answered {
  /// The request's number.
  pub request: u32,
  pub asked: Asked,
  pub answer: Answer,
}

/// Settles a promise from whatever thread has what it was waiting for.
type Settles<T> = JsDeferred<T, Box<dyn FnOnce(Env) -> Result<T> + Send>>;

/// A promise, and what settles it.
fn promised<'env, T: ToNapiValue + 'static>(
  env: &'env Env,
) -> Result<(Settles<T>, PromiseRaw<'env, T>)> {
  let (settles, promise) = env.create_deferred()?;
  // The promise is the one just made for this very call.
  Ok((settles, PromiseRaw::new(env.raw(), promise.value().value)))
}

/// What is known of who the engine is.
enum Greeting {
  /// Nothing yet, and these wait to hear.
  Waiting(Vec<Settles<Named>>),
  Named(Named),
  /// It went before it said, and this is why.
  Gone(String),
}

fn held<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
  lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A chess engine run as a program of its own, and talked to for as long as it runs.
///
/// It starts the program, greets it, and keeps the conversation in order: one position is
/// searched at a time, requests wait their turn, and every request is answered once, with
/// the game and the position it was asked about beside the answer. An answer may be that
/// the engine is gone. That is an answer, and is not thrown.
///
/// Nothing here is an engine. The host installs one and says where it is.
#[napi]
pub struct Engine {
  engine: Arc<chessdown_engine::Engine>,
  greeting: Arc<Mutex<Greeting>>,
}

#[napi]
impl Engine {
  /// Starts an engine and greets it. With no program named it runs the one
  /// `Engine.command()` finds. A program that cannot be started is an engine that is gone:
  /// nothing is thrown, `ready` rejects, and every request is answered as failed.
  #[napi(constructor)]
  pub fn new(settings: Option<EngineSettings>) -> Result<Self> {
    let settings = settings.unwrap_or(EngineSettings {
      command: None,
      args: None,
      greeting_timeout_ms: None,
      silence_timeout_ms: None,
    });
    let milliseconds = |value: Option<f64>, name: &str| {
      value
        .map(|value| whole_count(value, name).map(Duration::from_millis))
        .transpose()
    };
    let (command, args) = match settings.command {
      Some(command) => (command, settings.args.unwrap_or_default()),
      None => {
        let found = Engine::command(None);
        (found.command, found.args)
      }
    };
    let mut run = chessdown_engine::EngineSettings::new(command, args);
    if let Some(allowed) = milliseconds(settings.greeting_timeout_ms, "greetingTimeoutMs")? {
      run.greeting_timeout = allowed;
    }
    run.silence_timeout = milliseconds(settings.silence_timeout_ms, "silenceTimeoutMs")?;

    let greeting = Arc::new(Mutex::new(Greeting::Waiting(Vec::new())));
    let heard = Arc::clone(&greeting);
    let engine = chessdown_engine::Engine::start(run, move |event| {
      let mut greeting = held(&heard);
      let (known, settle): (Greeting, fn(Settles<Named>, &Greeting)) = match event {
        EngineEvent::Named {
          name,
          author,
          options,
        } => (
          Greeting::Named(Named {
            name,
            author,
            options: options.iter().map(OfferedOption::from).collect(),
          }),
          |settles, known| {
            if let Greeting::Named(named) = known {
              let named = named.clone();
              settles.resolve(Box::new(move |_| Ok(named)));
            }
          },
        ),
        EngineEvent::Gone(reason) => (Greeting::Gone(reason), |settles, known| {
          if let Greeting::Gone(reason) = known {
            settles.reject(Error::from_reason(reason.clone()));
          }
        }),
      };
      // Who an engine is stays known when it goes. Only what was still waited for changes.
      if let Greeting::Waiting(waiting) = &mut *greeting {
        for settles in std::mem::take(waiting) {
          settle(settles, &known);
        }
        *greeting = known;
      }
    });
    Ok(Engine {
      engine: Arc::new(engine),
      greeting,
    })
  }

  /// The engine to run when a caller names none: the one `named` says, or with nothing
  /// given the one the environment's `CHESSDOWN_ENGINE` names, and otherwise `stockfish`
  /// wherever the path finds it. A file of JavaScript, which is how Stockfish built as
  /// WebAssembly comes, is run with this Node.
  #[napi]
  pub fn command(named: Option<String>) -> EngineCommand {
    let named = named.or_else(|| std::env::var("CHESSDOWN_ENGINE").ok());
    // This is run by Node, so the program this is part of is Node.
    let node = std::env::current_exe()
      .ok()
      .and_then(|node| node.to_str().map(str::to_owned))
      .unwrap_or_else(|| "node".to_owned());
    let (command, args) = chessdown_engine::command(named.as_deref(), &node);
    EngineCommand { command, args }
  }

  /// Who the engine is and what it can be set to, once it has said. Rejects if it is gone
  /// before that: no such program, a program that ended, or one that did not answer its
  /// greeting in time.
  #[napi]
  pub fn ready<'env>(&self, env: &'env Env) -> Result<PromiseRaw<'env, Named>> {
    let (settles, promise) = promised::<Named>(env)?;
    match &mut *held(&self.greeting) {
      Greeting::Waiting(waiting) => waiting.push(settles),
      Greeting::Named(named) => {
        let named = named.clone();
        settles.resolve(Box::new(move |_| Ok(named)));
      }
      Greeting::Gone(reason) => settles.reject(Error::from_reason(reason.clone())),
    }
    Ok(promise)
  }

  /// Asks what the engine finds in a position of a game. Resolves with the answer and what
  /// it was asked about, or with `null` when the game has no such position. The game may
  /// go on at once: the request is about the game as it stood.
  ///
  /// `onProgress` is called with each line of the search that has a score, as it is
  /// written. `signal` takes the request back when it aborts, and the request is then
  /// answered as cancelled.
  ///
  /// What a caller got wrong, such as a limit that would end no search, is thrown here and
  /// not from the promise.
  #[napi]
  pub fn ask<'env>(
    &self,
    env: &'env Env,
    game: &ChessDown,
    ask: Ask,
    on_progress: Option<Function<'env, Progress, ()>>,
    signal: Option<AbortSignal>,
  ) -> Result<PromiseRaw<'env, Option<Answered>>> {
    let ask = ask.read()?;
    // Called from the engine's thread, and never waited on there. It does not keep Node
    // running by itself: the promise does that until it is settled.
    let progress = on_progress
      .map(|told| {
        told
          .build_threadsafe_function::<Progress>()
          .callee_handled::<false>()
          .weak::<true>()
          .build()
      })
      .transpose()?;
    let (settles, promise) = promised::<Option<Answered>>(env)?;
    // The answer settles it. With no such position nothing was asked, and this does.
    let settles = Arc::new(Mutex::new(Some(settles)));
    let answered = Arc::clone(&settles);
    let made = self
      .engine
      .ask(ask.request(&game.game), move |told| match told {
        chessdown::SessionOutput::Progress {
          request,
          asked,
          rank,
          analysis,
        } => {
          if let Some(progress) = &progress {
            progress.call(
              Progress {
                request: request.into(),
                asked: (&asked).into(),
                rank,
                analysis: (&analysis).into(),
              },
              ThreadsafeFunctionCallMode::NonBlocking,
            );
          }
        }
        chessdown::SessionOutput::Answered {
          request,
          asked,
          answer,
        } => {
          if let Some(settles) = held(&answered).take() {
            let answered = Answered {
              request: request.into(),
              asked: (&asked).into(),
              answer: (&answer).into(),
            };
            settles.resolve(Box::new(move |_| Ok(Some(answered))));
          }
        }
        // A line to send and an engine's name are no part of what is said of a request.
        chessdown::SessionOutput::Send(_) | chessdown::SessionOutput::Named { .. } => {}
      });
    match (made, signal) {
      (None, _) => {
        if let Some(settles) = held(&settles).take() {
          settles.resolve(Box::new(|_| Ok(None)));
        }
      }
      (Some(request), Some(signal)) => {
        // A signal that has already aborted has the request taken back here and now.
        let engine = Arc::clone(&self.engine);
        signal.on_abort(move || engine.cancel(request));
      }
      (Some(_), None) => {}
    }
    Ok(promise)
  }

  /// Whether the engine can be set to these options: `null` when it can, and otherwise the
  /// first thing that is wrong. Until the engine has said what it can be set to, which is
  /// when `ready` resolves, no options fit.
  #[napi]
  pub fn fit_options(&self, options: EngineOptions) -> Result<Option<Unsupported>> {
    Ok(self.engine.fit(&options.read()?).err().map(Into::into))
  }

  /// Ends the engine, and returns when its program has ended. Every request that waits,
  /// and every one asked after, is answered as failed. Closed twice, it is closed.
  #[napi]
  pub fn close(&self) {
    self.engine.close();
  }
}
