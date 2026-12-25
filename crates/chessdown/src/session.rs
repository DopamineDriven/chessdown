//! A conversation with one engine, with no engine in it.
//!
//! An engine is a program that stays running. It is told things in lines, answers in lines
//! when it gets to them, and searches one position at a time until it is done or told to
//! stop. Something has to keep its place in that: what has been sent, what is still owed an
//! answer, and whose answer a line is. A [`Session`] is that and nothing more. It starts no
//! program, reads no pipe and has no clock, so it is the same on every target, and whatever
//! does hold the engine stays small.
//!
//! A session is told three things, each as it happens: what a caller asks, with
//! [`Session::ask`] and [`Session::cancel`]; each line the engine wrote, with
//! [`Session::read`]; and that the engine is gone, with [`Session::gone`]. To each it
//! answers with a list of [`SessionOutput`]: lines to send to the engine, in order, and what
//! there is to tell the caller.
//!
//! The rules it keeps:
//!
//! - The engine is greeted once, and nothing else is sent until it has said who it is.
//! - One position is searched at a time. Requests wait their turn in the order they came.
//! - An engine is set only to what it said, in its greeting, that it can be set to. A
//!   request for anything else fails when its turn comes, and the engine is sent nothing of
//!   it. An engine does not say when it is sent a value it does not take, so the answer
//!   would otherwise claim a setting that was never in force. No request can be made of an
//!   engine that does not play Chess960.
//! - Before a position is sent the engine is set as the request says, if it is not already,
//!   and told of a new game, if this is another game than the last or the request says so.
//!   Whenever either was sent, the engine is asked whether it is ready, and the position
//!   waits until it says it is.
//! - A search that is taken back is told to stop, and the next position waits for that
//!   search's best move. An engine writes one for every search, a stopped one included, and
//!   a position sent before it would be answered by the wrong move.
//! - Every request is answered once, with what it was asked about beside the answer: the
//!   game, how the game stood, and the position. An answer that comes late cannot be taken
//!   for an answer about anything else.
//! - A game that is over is answered from what has come of it, and the engine is not asked.

use std::collections::VecDeque;
use std::fmt;

use crate::analysis::{Analysis, Evaluation};
use crate::error::{IllegalMove, OptionError, ParseMoveError};
use crate::game::{Game, Status};
use crate::moves::Move;
use crate::position::Position;
use crate::uci::{EngineLine, EngineOptions, Info, Limit, OfferedOption, ScoreBound};

/// Which request an answer is to: the number its session gave it. A session numbers its
/// requests from 1 in the order they are asked, so no two have the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequestId(u32);

impl From<u32> for RequestId {
  fn from(number: u32) -> RequestId {
    RequestId(number)
  }
}

impl From<RequestId> for u32 {
  fn from(request: RequestId) -> u32 {
    request.0
  }
}

impl fmt::Display for RequestId {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

/// What is asked of an engine: what it finds in one position of a game.
#[derive(Debug, Clone)]
pub struct Request<'a> {
  /// The caller's name for the game. It comes back with the answer, and an engine is told
  /// of a new game when it is not the name of the game before.
  pub game_id: &'a str,
  pub game: &'a Game,
  /// Which position: the one after so many moves. `None` is the one the game has reached.
  pub ply: Option<usize>,
  /// How far the engine is to search.
  pub limit: Limit,
  /// What the engine is to be set to for this search.
  pub options: EngineOptions,
  /// Whether the engine is to forget what it has searched before. Two searches of a
  /// position need not agree otherwise, even to the same depth.
  pub fresh: bool,
}

/// What a request was about, as it was when it was asked. It comes back with everything a
/// session says of the request, so that an answer is never taken for one about a game that
/// has moved on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
  /// The caller's name for the game.
  pub game_id: String,
  /// [`Game::revision`] when it was asked.
  pub revision: u32,
  /// How many moves led to the position.
  pub ply: usize,
  pub position: Position,
}

/// What a session answers with: a line for the engine, or something for the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionOutput {
  /// A line to send to the engine, as it is and with a line's end after it.
  Send(String),
  /// The engine has said who it is and what it can be set to, and can be asked. A name or
  /// an author may be missing: an engine need not give them.
  Named {
    name: Option<String>,
    author: Option<String>,
    /// Everything the engine said it can be set to, in the order it said so.
    /// [`EngineOptions::fit`] says whether options suit it.
    options: Vec<OfferedOption>,
  },
  /// How a search stands: one line the engine wrote of it that has a score.
  Progress {
    request: RequestId,
    asked: Asked,
    /// Which of the engine's lines this is, when it is asked for more than one. Its best
    /// is 1.
    rank: u32,
    /// The line, read against the position. It has no best move yet: the engine names the
    /// move it will play when the search ends. [`Analysis::bound`] says when the score is
    /// only a bound.
    analysis: Analysis,
  },
  /// A request has its answer. One comes for every request, and one only.
  Answered {
    request: RequestId,
    asked: Asked,
    answer: Answer,
  },
}

/// The answer to a request.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
  clippy::large_enum_variant,
  reason = "an answer is made once and handed over, and a box would only be in the way of reading it"
)]
pub enum Answer {
  /// What the engine found.
  Found {
    /// What the engine calls itself, with its version.
    engine: Option<String>,
    /// The engine's best line as it stood when the search ended, with the move it chose.
    /// It is from the last line whose score was the search's own. A search that ended with
    /// only bounds to show is answered from the last of them, and
    /// [`Analysis::bound`] says so.
    analysis: Analysis,
  },
  /// The game is over, and the engine was not asked.
  Over {
    status: Status,
    /// How a position stands in which nothing is left to play: mate in no moves for the
    /// winner, and level for a draw. It is what an engine says of such a position when it
    /// is asked all the same.
    evaluation: Evaluation,
  },
  /// The request was taken back before it was answered.
  Cancelled,
  /// No answer is coming.
  Failed(Failure),
}

/// Why a request has no answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
  /// The engine is gone, with what was said of it: that its program ended, or that it
  /// stopped answering.
  #[error("the engine is gone: {0}")]
  Gone(String),
  /// The engine named no move for a position that has one.
  #[error("the engine named no move for a position that has one")]
  NoMove,
  /// What the engine wrote in a move's place is no move.
  #[error("the engine's best move: {0}")]
  NotAMove(#[source] ParseMoveError),
  /// The engine's move cannot be played in the position it was asked about.
  #[error("the engine's best move {0} is not a legal move in the position it was asked about")]
  Illegal(Move),
  /// The engine cannot be set as the request said: it has no such option, or does not take
  /// that value for it. It was sent nothing of the request.
  #[error(transparent)]
  Unsupported(#[from] OptionError),
}

/// A request that waits its turn.
#[derive(Debug, Clone)]
struct Waiting {
  request: RequestId,
  asked: Asked,
  /// The line that tells the engine the position.
  told: String,
  limit: Limit,
  options: EngineOptions,
  fresh: bool,
}

/// A search the engine has been told to make.
#[derive(Debug, Clone)]
struct Search {
  /// Who waits for it. Nobody, once the request has been taken back: the engine has been
  /// told to stop, and what it still writes of the search is passed over.
  wanted: Option<(RequestId, Asked)>,
  /// The last line of the engine's best whose score was the search's own.
  exact: Option<Info>,
  /// The last whose score was only a bound, for a search that ends with no other.
  bound: Option<Info>,
}

impl Search {
  /// A line the engine wrote of the search. It is told when somebody still waits and it
  /// has a score: one without is how busy the engine is, and says nothing of the position.
  fn heard(&mut self, info: Info) -> Option<SessionOutput> {
    let (request, asked) = self.wanted.as_ref()?;
    info.score?;
    // With no best move there is nothing here for the position to refuse.
    let analysis = Analysis::new(&asked.position, &info, None).ok()?;
    let rank = info.multipv.unwrap_or(1);
    let output = SessionOutput::Progress {
      request: *request,
      asked: asked.clone(),
      rank,
      analysis,
    };
    if rank == 1 {
      match info.bound {
        ScoreBound::Exact => self.exact = Some(info),
        ScoreBound::Lower | ScoreBound::Upper => self.bound = Some(info),
      }
    }
    Some(output)
  }

  /// The search has ended with this for its best move. The answer to whoever waits.
  fn ended(
    &mut self,
    best: Result<Option<Move>, ParseMoveError>,
    engine: Option<String>,
  ) -> Option<SessionOutput> {
    let (request, asked) = self.wanted.take()?;
    let answer = match best {
      Err(unread) => Answer::Failed(Failure::NotAMove(unread)),
      // A position with no move is never sent, so this is an engine that disagrees about
      // what the position is.
      Ok(None) => Answer::Failed(Failure::NoMove),
      Ok(Some(best)) => {
        let info = self.exact.take().or(self.bound.take()).unwrap_or_default();
        match Analysis::new(&asked.position, &info, Some(best)) {
          Ok(analysis) => Answer::Found { engine, analysis },
          Err(IllegalMove(best)) => Answer::Failed(Failure::Illegal(best)),
        }
      }
    };
    Some(SessionOutput::Answered {
      request,
      asked,
      answer,
    })
  }
}

/// Where a conversation is.
#[derive(Debug, Clone)]
enum Phase {
  /// Nothing has been sent.
  New,
  /// The engine has been greeted and has not yet said `uciok`.
  Greeting,
  /// The engine can be told the next thing.
  Idle,
  /// The engine has been set or told of a new game, and asked whether it is ready. The
  /// request this was for goes when it says so, unless it has been taken back.
  Preparing(Option<Waiting>),
  /// The engine is searching, and has not yet written its best move.
  Searching(Search),
  /// The engine is gone, with what was said of it.
  Gone(String),
}

/// A conversation with one engine: what to send it, and what its lines are answers to.
///
/// One session is for one running engine, from its first line to its last. An engine that
/// is started again is another conversation and needs a new session.
#[derive(Debug, Clone)]
pub struct Session {
  phase: Phase,
  name: Option<String>,
  author: Option<String>,
  /// What the engine said it can be set to, while it was being greeted.
  offered: Vec<OfferedOption>,
  /// What the engine was last set to.
  set: Option<EngineOptions>,
  /// The game the engine was last told of.
  game: Option<String>,
  /// The requests that wait their turn, the next one first.
  waiting: VecDeque<Waiting>,
  /// The number the next request gets.
  next: u32,
}

impl Default for Session {
  fn default() -> Session {
    Session::new()
  }
}

impl Session {
  /// A conversation in which nothing has been said.
  pub fn new() -> Session {
    Session {
      phase: Phase::New,
      name: None,
      author: None,
      offered: Vec::new(),
      set: None,
      game: None,
      waiting: VecDeque::new(),
      next: 1,
    }
  }

  /// Greets the engine, if it has not been. The first request does this by itself, so it
  /// is for a caller that wants the engine's name before it asks anything.
  pub fn start(&mut self) -> Vec<SessionOutput> {
    match self.phase {
      Phase::New => {
        self.phase = Phase::Greeting;
        vec![send("uci")]
      }
      _ => Vec::new(),
    }
  }

  /// What the engine said it can be set to, in the order it said so. Empty until the engine
  /// has said all of it, which is when it is named. [`EngineOptions::fit`] holds options
  /// against it.
  pub fn offered(&self) -> &[OfferedOption] {
    match self.phase {
      Phase::New | Phase::Greeting => &[],
      Phase::Idle | Phase::Preparing(_) | Phase::Searching(_) | Phase::Gone(_) => &self.offered,
    }
  }

  /// Asks what the engine finds in a position of a game. Gives the request's number, and
  /// what to do about it now: lines to send, if the engine can be told at once, and the
  /// answer itself for a game that is over or an engine that is gone.
  ///
  /// `None` when the game has no such position, and then nothing was asked.
  pub fn ask(&mut self, request: Request<'_>) -> Option<(RequestId, Vec<SessionOutput>)> {
    let game = request.game;
    let ply = request.ply.unwrap_or(game.ply());
    let told = game.uci_position_at(ply)?;
    let position = *game.inspect(ply)?.position;
    let id = RequestId(self.next);
    self.next = self.next.wrapping_add(1);
    let asked = Asked {
      game_id: request.game_id.to_owned(),
      revision: game.revision(),
      ply,
      position,
    };
    let answered = |asked, answer| {
      let answered = SessionOutput::Answered {
        request: id,
        asked,
        answer,
      };
      Some((id, vec![answered]))
    };
    // Only the position a game has reached can be one in which it is over. Every earlier
    // one had a move played from it.
    let over = (ply == game.ply()).then(|| game.status());
    if let Some((status, evaluation)) = over.and_then(decided) {
      return answered(asked, Answer::Over { status, evaluation });
    }
    if let Phase::Gone(reason) = &self.phase {
      return answered(asked, Answer::Failed(Failure::Gone(reason.clone())));
    }
    self.waiting.push_back(Waiting {
      request: id,
      asked,
      told,
      limit: request.limit,
      options: request.options,
      fresh: request.fresh,
    });
    let mut outputs = self.start();
    self.advance(&mut outputs);
    Some((id, outputs))
  }

  /// Takes a request back. It is answered at once, as cancelled, and nothing more is said
  /// of it. A search that was running for it is told to stop.
  ///
  /// A request that has its answer already, or that there never was, is left alone.
  pub fn cancel(&mut self, request: RequestId) -> Vec<SessionOutput> {
    let cancelled = |asked| SessionOutput::Answered {
      request,
      asked,
      answer: Answer::Cancelled,
    };
    let turn = self
      .waiting
      .iter()
      .position(|waiting| waiting.request == request);
    if let Some(waiting) = turn.and_then(|turn| self.waiting.remove(turn)) {
      return vec![cancelled(waiting.asked)];
    }
    match &mut self.phase {
      // The engine was only being made ready for it. Nothing of it has been sent that has
      // to be undone, and its position never will be.
      Phase::Preparing(prepared) if prepared.as_ref().is_some_and(|it| it.request == request) => {
        prepared
          .take()
          .map(|waiting| cancelled(waiting.asked))
          .into_iter()
          .collect()
      }
      Phase::Searching(search) if search.wanted.as_ref().is_some_and(|it| it.0 == request) => {
        search
          .wanted
          .take()
          .map(|(_, asked)| vec![cancelled(asked), send("stop")])
          .unwrap_or_default()
      }
      _ => Vec::new(),
    }
  }

  /// Hears one line the engine wrote. A line nothing waits for is passed over.
  pub fn read(&mut self, line: &str) -> Vec<SessionOutput> {
    let mut outputs = Vec::new();
    let said = EngineLine::read(line);
    match &mut self.phase {
      Phase::Greeting => match said {
        EngineLine::Name(name) => self.name = Some(name),
        EngineLine::Author(author) => self.author = Some(author),
        EngineLine::Offered(offered) => self.offered.push(offered),
        EngineLine::UciOk => {
          outputs.push(SessionOutput::Named {
            name: self.name.clone(),
            author: self.author.clone(),
            options: self.offered.clone(),
          });
          self.phase = Phase::Idle;
        }
        _ => {}
      },
      Phase::Preparing(prepared) => {
        if said == EngineLine::ReadyOk {
          let prepared = prepared.take();
          self.phase = Phase::Idle;
          if let Some(next) = prepared {
            self.search(next, &mut outputs);
          }
        }
      }
      Phase::Searching(search) => match said {
        EngineLine::Info(info) => outputs.extend(search.heard(info)),
        EngineLine::BestMove { best, .. } => {
          outputs.extend(search.ended(best, self.name.clone()));
          self.phase = Phase::Idle;
        }
        _ => {}
      },
      Phase::New | Phase::Idle | Phase::Gone(_) => {}
    }
    self.advance(&mut outputs);
    outputs
  }

  /// Hears that the engine is gone, and why: its program ended, or it stopped answering,
  /// which only what holds the engine can notice. Every request that waits is answered as
  /// failed, and so is every one asked after. Nothing more is sent.
  pub fn gone(&mut self, reason: &str) -> Vec<SessionOutput> {
    if matches!(self.phase, Phase::Gone(_)) {
      return Vec::new();
    }
    let wanted = match std::mem::replace(&mut self.phase, Phase::Gone(reason.to_owned())) {
      Phase::Preparing(prepared) => prepared.map(|waiting| (waiting.request, waiting.asked)),
      Phase::Searching(search) => search.wanted,
      // An engine that went before it had said all it can be set to has said nothing that
      // can be relied on.
      Phase::New | Phase::Greeting => {
        self.offered.clear();
        None
      }
      Phase::Idle | Phase::Gone(_) => None,
    };
    let waiting = self
      .waiting
      .drain(..)
      .map(|waiting| (waiting.request, waiting.asked));
    wanted
      .into_iter()
      .chain(waiting)
      .map(|(request, asked)| SessionOutput::Answered {
        request,
        asked,
        answer: Answer::Failed(Failure::Gone(reason.to_owned())),
      })
      .collect()
  }

  /// Takes the next request that waits, if the engine can be told of it now. One the
  /// engine cannot be set for is answered here, and the one behind it has its turn.
  fn advance(&mut self, outputs: &mut Vec<SessionOutput>) {
    while matches!(self.phase, Phase::Idle) {
      let Some(next) = self.waiting.pop_front() else {
        return;
      };
      match next.options.fit(&self.offered) {
        Ok(()) => self.begin(next, outputs),
        Err(unfit) => outputs.push(SessionOutput::Answered {
          request: next.request,
          asked: next.asked,
          answer: Answer::Failed(Failure::Unsupported(unfit)),
        }),
      }
    }
  }

  /// Sets the engine for a request and tells it of a new game, as far as either is needed,
  /// and then has it search.
  fn begin(&mut self, next: Waiting, outputs: &mut Vec<SessionOutput>) {
    let mut prepared = false;
    if self.set.as_ref() != Some(&next.options) {
      outputs.extend(next.options.commands().into_iter().map(SessionOutput::Send));
      self.set = Some(next.options.clone());
      prepared = true;
    }
    if next.fresh || self.game.as_deref() != Some(next.asked.game_id.as_str()) {
      outputs.push(send("ucinewgame"));
      self.game = Some(next.asked.game_id.clone());
      prepared = true;
    }
    if prepared {
      // Setting an engine and clearing what it has searched both take it time, and it
      // says when it is done only if it is asked.
      outputs.push(send("isready"));
      self.phase = Phase::Preparing(Some(next));
    } else {
      self.search(next, outputs);
    }
  }

  /// Tells the engine a position and has it search.
  fn search(&mut self, next: Waiting, outputs: &mut Vec<SessionOutput>) {
    outputs.push(SessionOutput::Send(next.told));
    outputs.push(SessionOutput::Send(next.limit.go()));
    self.phase = Phase::Searching(Search {
      wanted: Some((next.request, next.asked)),
      exact: None,
      bound: None,
    });
  }
}

fn send(line: &str) -> SessionOutput {
  SessionOutput::Send(line.to_owned())
}

/// What has come of a game that is over, and how its last position stands for that. `None`
/// for a game that goes on.
fn decided(status: Status) -> Option<(Status, Evaluation)> {
  match status {
    Status::Ongoing => None,
    Status::Checkmate { winner } => Some((status, Evaluation::Mate { winner, moves: 0 })),
    Status::Draw(_) => Some((status, Evaluation::Centipawns(0))),
  }
}

#[cfg(test)]
mod tests;
