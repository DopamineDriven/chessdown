# ChessDown · Phase two: talking to an engine

Written 2026-12-24, revised the same day after the review in `reference/convo-II.md`, and agreed. What is built so far is at the end.

## What it is for

- A server in Node needs Stockfish's answers as typed data: an evaluation of every position, a hint, and an engine that can take a seat.
- ChessDown 0.1.0 owns the rules and the record. Phase two adds the conversation with an engine, in ChessDown's own types.
- The browser app does this today with two workers and a hand-written `Engine` class that hands back raw text.

## What I would build

1. **UCI as text, in the core crate.** A new module, pure, with no IO, so it compiles for every target and stays MIT.
   - **It writes** `position fen <start> moves …` from a `Game`, always from the start, so repetition and the clocks are the game's own. It writes `go` with one of three limits (a depth, a count of nodes, a time), the handshake, and the options: threads, hash, lines, win-draw-loss, tablebases, skill level and Elo. `UCI_Chess960` is always on and is not an option.
   - **It reads** `id`, `uciok`, `readyok`, `bestmove` and every field of an `info` line from the start: depth, selective depth, the line's number, score as centipawns or mate with its bound, win-draw-loss, nodes, nodes a second, hash use, tablebase hits, time, and the line. Like the SAN and PGN readers it is forgiving: a word it does not know is passed over, and nothing panics.
   - **`bestmove (none)` is read as no move**, never as a move. Stockfish answers it for a side that is mated or stalemated, and for nothing else. It is a guard for a caller's mistake.
   - **It gives an `Analysis`** typed against the position, with what the server stores: the best move and the line as moves told in full, so both UCI and SAN are there; the score and the win-draw-loss from White's side; a mate counted in moves; the counters; and the engine's name.
   - **A line that stops being legal partway is kept up to there.** `Analysis` says where it stopped and keeps the engine's text whole.
2. **A session with no IO, in the same crate.** A state machine that is fed what happens and answers with lines to send and events.
   - **It is fed three things**: the engine's lines, the caller's requests, and word that the engine is gone. It has no clock, so the pipe is what notices a process that has ended or one that has gone silent, and says so. Every request still waiting then fails with the reason.
   - **It holds the rules your `Engine` class has now**: one handshake, one search at a time, and a stopped search's `bestmove` waited for before the next position is sent.
   - **It waits for `readyok` after `ucinewgame`**, and after options change, before it sends a position.
   - **Every result carries what it was asked about**: the game, its revision and the position. A late answer then lands nowhere else, as with a stale `play`.
   - **Every `info` is an event**, marked when its score is only a bound, and the last exact one becomes the `Analysis`. A live bar wants them all.
   - **A finished game is answered from its status** and the engine is not asked.
3. **The pipe, in TypeScript.**
   - **For Node**, a small `Engine`: a child process and a line reader around the session, shipped as an entry of the main package the way `ChessWorker` is of the wasm one. The engine is a command the host gives: `stockfish` on the path, or `node` and the path to the WASM build. An environment variable is looked at first, then the path.
   - **For a page**, the same session over a `Worker`, in the wasm package.

## Where the pdfdown-ocr shape fits, and where it bends

- **It fits the packaging.** An optional feature on the binding crate becomes a second npm package with its own manifest and fewer targets. The host installs the engine, the package finds it, and the package stays MIT because it holds no Stockfish code and no Stockfish binary.
- **It bends at how the work runs.** `ocrdown` links Tesseract and calls it once for each request, on a thread pool. Stockfish gives nothing to link. It is a program that stays running, talks in a stream, and has to be interrupted.
- So a `chessdown-stocked` superset would be steps 1 and 2 plus a driver in Rust: a thread that reads the engine, a threadsafe callback into JavaScript, and methods that take `&self`, since napi-rs keeps an instance borrowed while a promise it handed out is pending. It could not exist on the wasm targets.
- **Both reviews now say the same**: build steps 1 to 3, and leave the superset unless something later asks for it.

## What holds for any engine work here

- **`UCI_Chess960` has to be on for every game, 518 included.** With it off Stockfish 19 writes a castle as `e1g1`. With it on, `e1h1`, which is the only way ChessDown takes one.
- **A depth limit alone does not make two runs agree.** The hash table carries over between searches in one process, more than one thread adds chance, and another build or network gives other numbers. For rows that are to be compared: one thread, a fixed hash, `ucinewgame` before each position, and the engine's name and options saved beside each row.
- **A cached evaluation has a natural key**: the four fields `same_position` compares, with the engine and the limit.
- **Checked against Stockfish 19 today**: `bestmove (none)` with `score mate 0` for a mated side and `score cp 0` for a stalemated one; `score mate 1` and the mating move one move before; `score mate -1` with the one legal move for a side about to be mated.

## Tests

- The reader and the session against recorded conversations: text recorded once from one pinned build of Stockfish and committed, replayed in every runtime as phase one's fixtures are. Replaying needs no engine.
- A property test: no order of requests, lines and endings panics, and no result goes to the wrong request.
- The page's transport against a worker that speaks a recorded conversation, in Chrome.
- A live test that finds an engine, or says it found none and passes.
- Deliberate breaks, as before.

## Order of work

1. The line types and the reader.
2. The writer, and `Analysis` typed against a position.
3. The session.
4. The binding, with each function on the class as well, and the fixtures across native, WASI and wasm.
5. `Engine` for Node with the live test, and the page's transport with its test.
6. Release 0.2.0.

## Decided (2026-12-24)

1. **A TypeScript `Engine` owns the process**, in the packages that exist. No `chessdown-stocked`.
2. **No engine among the test dependencies.** Conversations are recorded once from one pinned build, Stockfish 19 from the `stockfish` npm package 19.0.2, and committed as text. Replaying them needs no engine, and that is what CI runs. The live test runs only where an engine is pointed at, and passes saying so where none is.
3. **The reader takes every field of an `info` line from the start**, and `Analysis` one line of moves. Several lines come later.
4. **The page's transport is built and tested here.** Switching the app in `portfolio-2025` is yours to call.
5. **A limit is a depth, a count of nodes and a time, any of them together.** Decided after step 3, from the server's side: a hint, an evaluation after each move and an engine's seat all want a depth with a time it may not outlast. A limit with nothing in it cannot be built.
6. **The session reads what the engine says it can be set to, and refuses the rest.** Also decided after step 3. The offers are handed out when the engine is named. A request for an option the engine does not have, or a value it does not take, fails naming the option, and that request alone. An engine with no `UCI_Chess960` is asked nothing.

## Not verified

- Stockfish as a native program: I have only run the WASM build under Node.
- What a depth of 12 costs on the server's machine.

## Read against the server's tables (2026-12-24)

`chess.prisma` in Slipstream, read on the day step 3 was built. What is built fills it:

- **`ChessPositionAnalysis`**: `matchId`, `ply` and `fen` are what every answer says it was asked about. `depth`, `selDepth`, `nodes`, `elapsedMs`, the score, the three odds, the best move and the line in UCI and in SAN are all in `Analysis`.
- **`ChessEngineSearch`** has `nodesPerSec`, `hashFull` and `tbHits` as well, which `Analysis` also carries.
- **`ChessEngineConfig`**: `threads`, `hashMb`, `multiPv`, `uciShowWdl`, `skillLevel` and `uciElo` are `EngineOptions`. `UCI_LimitStrength` is written from whether there is an Elo, on every change of options, as the column's comment asks. `engineVersion` is the engine's own name, which comes with every answer.

Four places where the two do not meet by themselves:

- **A row can hold three limits.** `maxDepth`, `maxNodes` and `moveTimeMs` are each nullable. `Limit` was one of the three when this was read, and takes them together since: see the last part of "Built so far".
- **`scoreMate` is one signed number, and a mate that has happened is 0.** Zero has no sign, so the column cannot say who was mated. `Evaluation::Mate` names the winner apart from the count. For the last position of a game the winner is on `ChessMatch`.
- **`principalVarSan` has to match `principalVarUci` move for move.** Both should be written from `Analysis.line`, which stops where a line stops being legal. `line_uci` is the engine's own text and can be longer.
- **`skillLevel` null is full strength, which is 20 here.** `moveTimeMs` is fractional and UCI takes whole milliseconds. `syzygyEnabled` is a yes or no, and `EngineOptions` wants the path.

## Built so far

### Step 1, the reader (2026-12-24)

Written test first. 149 tests pass, 12 of them new, and formatting and Clippy are clean. Nothing is committed.

- **`crates/chessdown/src/uci.rs`**: `EngineLine::read(line)` reads one line an engine wrote and never fails. It gives the engine's name and author, `uciok`, `readyok`, an `Info`, a `BestMove`, or `Other` for a line it keeps nothing of. With it `Info`, `Score`, `ScoreBound` and `Wdl`.
- **`crates/chessdown-node/__test__/fixtures/stockfish.txt`**: fourteen conversations with Stockfish 19, 294 lines, recorded once from the build your app ships, run from the app's checkout. Nothing was installed here. The top of the file says how it was made.
- **What a line says is from the side to move**, as the engine has it. Turning it to White's side needs the position, which is step 2.

What the tests settle:

- **Every line Stockfish wrote in the recording is read as what it says.** The test finds each field a second way, on its own, and compares: 142 `info` lines, 14 best moves, the handshake, and the lines the reader has no use for.
- **Each field once by hand**, from lines as Stockfish wrote them: a score in centipawns and as a mate of 1, -1 and 0, a lower and an upper bound, win-draw-loss, a castle and a promotion in a line of play, and which of three lines a line is.
- **No move is never a move.** `bestmove (none)` and the protocol's `0000` are read as no move. A best move that is neither still ends the search and says what was wrong with it.
- **The reader is forgiving and never panics**: a word it does not know, a number that is no number, a line of play that stops being moves, and any text at all, by a property test.

I broke the reader on purpose 21 ways. All 21 were caught.

Two things the recording showed that the session has to respect:

- **A stopped search can end on a bound.** The last `info` before `bestmove` was an `upperbound` in both stopped searches, so the `Analysis` has to come from the last line that was exact.
- **Stockfish 19 writes no `tbhits` without tablebases** and no `currmove` in these searches. The reader takes both, by the protocol's wording and not from the recording.

### Step 2, the writer and `Analysis` (2026-12-24)

Written test first. 166 tests pass, 17 of them new, and formatting, Clippy and the docs are clean. Nothing is committed.

- **`crates/chessdown/src/uci.rs`**, the writer:
  - `Game::uci_position()` is the game as an engine is told it: `position fen <start> moves …`, from the start with every move that stands. `Game::uci_position_at(ply)` is the same for an earlier position, and `None` past the end.
  - `Limit` is a depth, a count of nodes or a time, and `Limit::go()` its line.
  - `EngineOptions` is threads, hash, lines, odds, skill level, a rating and a tablebase path. `commands()` writes every option every time in one fixed order, `UCI_Chess960 true` first. Its defaults are Stockfish's own.
- **`crates/chessdown/src/analysis.rs`**: `Analysis::new(position, info, best)` reads one `info` line and the engine's move against the position asked about. With it `Evaluation` and `Odds`, both from White's side.
- **`Position::described_line(moves)`** tells a line of moves in full, as far as it can be played.
- **`stockfish.txt`** has five more conversations, 19 in all and 342 lines: two searches with Black to move, one with every option set, one held to a rating, and one sent an option the engine does not have.

What the tests settle:

- **What is written is, to the letter, what Stockfish was sent.** The `position` lines, the three limits and two whole lists of options are compared with the lines in the recording, which Stockfish searched from.
- **The defaults are the engine's.** Each default is checked against the `option` line Stockfish wrote for it. `UCI_Chess960` is the one exception, and is always on.
- **A score, the odds and a bound are White's, whoever was to move.** Each is checked for both sides: a score and the odds from recorded lines, a mate of 1, -1, 0 and -3, and a bound in both directions.
- **Every line Stockfish wrote can be played where it was asked.** All 168 `info` lines in the recording are legal to their last move in the position named by the `position` line before them, and all 18 best moves can be played.
- **A best move the position does not allow is refused.** A line that stops being legal is kept as far as it went, and the engine's own line is kept whole beside it.

I broke the new code on purpose 54 ways. 52 were caught. Two were not, and each now has a test: tablebase hits dropped on the way into an `Analysis`, and the rating and the tablebase path written in the other order.

Three things the recording showed:

- **The move an engine plays need not begin the line it reports.** Held to a rating of 1500, Stockfish wrote a last line beginning `d2d4 d7d6` and then `bestmove d2d3 ponder h7h5`. So `Analysis.best` is the `bestmove` and is kept apart from `Analysis.line`. The reply it named is not that line's second move either, and can be played after `d2d3`.
- **An option the engine does not have is answered in words**: `No such option: SyzygyPath`, on a line of its own, and the search goes on. The reader has it as `Other`. Whether the session reports it is for step 3.
- **`Analysis` does not carry the engine's name yet.** A line alone does not have it. The session knows it from the handshake and attaches it in step 3.

### Step 3, the session (2026-12-24)

Written test first. 200 tests pass, 34 of them new, and formatting, Clippy and the docs are clean. Nothing is committed.

- **`crates/chessdown/src/session.rs`**: `Session`, a conversation with one engine that holds no engine. It has five verbs, and each answers with a list of `SessionOutput`: lines to send, and what to tell the caller.
  - `start()` greets the engine, once.
  - `ask(Request)` asks what the engine finds in a position of a game, and gives the request's number. `None` when the game has no such position.
  - `cancel(RequestId)` takes a request back.
  - `read(line)` hears one line the engine wrote.
  - `gone(reason)` hears that the engine ended or went silent.
- **A `Request`** is the game, the caller's name for it, an optional ply, a `Limit`, the `EngineOptions` for this search, and whether the engine forgets first.
- **A `SessionOutput`** is one of four: `Send`, a line for the engine; `Named`, the engine's name and author once it has said them; `Progress`, one scored line of a search as an `Analysis`; `Answered`, the one answer every request gets.
- **An `Answer`** is one of four: `Found` with the engine's name and the `Analysis`; `Over` with the game's status and how its last position stands; `Cancelled`; `Failed` with a `Failure`.
- **`stockfish.txt`** has three more conversations, 22 in all. Each is whole, with an engine started for it, and has a third kind of line: what the caller did, where it did it. So one file says what was asked, what had to be sent, and what Stockfish answered.

The rules it keeps, each of them a decision of this step:

- **Requests wait their turn.** One position is searched at a time, in the order asked. The app's `Engine` keeps only the latest request. A caller gets that here by taking the one before back.
- **The options go with the request.** They are sent whole when they differ from what the engine was last set to, and not otherwise.
- **`ucinewgame` goes when the request says `fresh`, or is about another game than the last.** The protocol asks for the second. The app sends it once, at the start.
- **`isready` follows whenever options or `ucinewgame` were sent**, and the position waits for `readyok`.
- **A request taken back is answered at once.** If it was being searched, `stop` goes, and the next position waits for that search's `bestmove`. What the engine writes of it meanwhile is dropped. There is no verb that stops a search and keeps what it found.
- **Only a line with a score is `Progress`.** A line that says how busy the engine is gives no event.
- **The answer is the last exact line of the engine's best.** A search with only bounds to show is answered from the last of them, marked. One with no line at all is answered with the move alone.
- **A game that is over is answered without the engine**, with mate in no moves for the winner, or level for a draw. Stockfish says the same of such a position when asked.
- **A best move that makes no sense fails that request alone**: text that is no move, a move the position does not allow, or no move where there is one. The next request goes as usual.
- **Requests are numbered from 1.**

What the tests settle:

- **The session tells Stockfish, to the letter, what the recording says it was told**, at the moment the recording says, for all three conversations. The lines sent were written out by hand before the session existed, and Stockfish answered them as recorded.
- **Every event in those conversations is checked against the recording**: each scored line, each answer, and that every request is answered once. The line an answer has to come from is found in the text by a second way.
- **Asked everything at once, the engine is told the same lines** as when asked one at a time.
- **Each rule above by hand**, 29 tests.
- **A property test**: whatever is asked and written, in whatever order, every request is answered once and with what it was asked about; nothing but `stop` is sent while the engine searches; nothing is sent while it is being made ready, before it is named, or after it is gone.

I broke the session on purpose 53 ways. 52 were caught. The one that was not numbered requests from 0, and now has a test. Two were caught by the property test alone, and each now has a plain test as well.

What the recordings showed:

- **A search to a count of nodes and a search for a time both ended on a bound**, as the stopped one did. So the last exact line is what an ordinary search needs too, and not only a stopped one.
- **Stockfish answers an option it does not have in words before `readyok`.** The session waits for `readyok` and nothing else. It does not report the remark.

### After step 3: several limits, and the engine's own options (2026-12-24)

The two questions step 3 left open were answered from the server's side, and both answers are built. Written test first. 211 tests pass, 11 of them new, and formatting, Clippy and the docs are clean. Nothing is committed.

- **`Limit` is now a depth, a count of nodes and a time, any of them together.** `Limit::new(depth, nodes, move_time_ms)` is the one way to make one. It refuses a limit with nothing in it, and one with a nought anywhere in it. `go()` writes the parts there are, always as `depth`, `nodes`, `movetime`.
- **The reader reads `option` lines**: `EngineLine::Offered` with an `OfferedOption`, which is the name and one of five kinds: a switch, a number with its range, a choice, a button, a text.
- **`EngineOptions::fit(offered)`** says whether an engine can be set as asked. Every option that would be written has to be offered, as the kind of thing it is, and a number has to be in the engine's range. The first that is not is the `OptionError`.
- **The session** keeps what the engine offers while it is greeted, hands it out in `Named`, and holds each request against it when its turn comes. One that does not fit is answered `Failed(Unsupported(…))`, the engine is sent nothing of it, and the request behind it goes.
- **`stockfish.txt`** has three more conversations, 25 in all: searches to two and three limits at once, a session asked for what this build cannot be set to, and what Stockfish itself says of a value out of range.

Decisions of this part:

- **Every option written has to be offered**, the six that are always written included. So an engine with no `Skill Level` or no `UCI_ShowWDL` is refused even at full strength with no odds asked for. Every Stockfish since 12 has all of them. Another engine would need the rule loosened.
- **No Chess960, no requests, and by the same rule.** `UCI_Chess960` is the first option written, so nothing fits an engine without it. There is no state of its own for this. `Named` still comes, with what the engine does offer.
- **A refusal comes when the request's turn comes**, which is at once for an engine doing nothing. `EngineOptions::fit` is public so a caller can ask before a match starts.
- **An option is known by its name in any case**, as the protocol has it.

What the tests settle:

- **Several limits are written as Stockfish was sent them**, and the recording shows each search ending at the first reached: a depth of 6 before ten seconds, 300 milliseconds at depth 17, 20,000 nodes at depth 11.
- **How deep a search got is the depth of its last exact line**: 16 and 10 for the two that were cut short, 6 and 12 for the two that reached their depth.
- **Each option one step inside what Stockfish says it takes fits, and one step outside does not**: threads, hash, lines, skill level and Elo at both ends, and tablebases, which this build does not have.
- **Every `option` line Stockfish wrote is read as what it says**, found a second way from the text. The kinds it has no line for, and a line that makes no sense, are by the protocol's wording.
- **A session asked for 64 threads, tablebases and an Elo of 100 sends Stockfish nothing**, as the recording has it, and then searches for a request it can be set for.

I broke the new code on purpose 37 ways. All 37 were caught.

Checked against Stockfish 19 here, and not only taken from the answer:

- **A limit of nothing is no limit.** Sent `go depth 0`, `go nodes 0` or `go movetime 0`, it searched to depth 20 in 700 milliseconds and stopped only when told to.
- **It says nothing of a value out of range.** `Threads 64`, `Skill Level 99`, `UCI_Elo 100`, an oversized `Hash`, `MultiPV 0` and `UCI_ShowWDL maybe` each got `readyok` and no remark. A name it does not have got `No such option`.

Not checked: whether the engine clamps such a value or ignores it. The session never sends one, so nothing here depends on it.

### Step 4, the binding (2026-12-24)

Written test first. The addon, its WASI fallback and both builds of the wasm package are built and tested. Nothing is committed.

- **`crates/chessdown-node/src/engine.rs`** holds what crosses to JavaScript of a conversation with an engine, and `lib.rs` the class and the function.
- **`Session`** is a class: `new Session()`, `start()`, `ask(game, ask)`, `cancel(request)`, `read(line)`, `gone(reason)`. Each gives an array of `SessionOutput`, and `ask` gives `{ request, outputs }`, or `null` for a position the game does not have.
- **`fitOptions(options, offered)`** is a function, and `session.fitOptions(options)` its twin on the class, asked about the engine the session talks to. Each gives `null`, or the first thing wrong.
- **`SessionOutput`** is a union on `type`: `send`, `named`, `progress`, `answered`. An answer is `found`, `over`, `cancelled` or `failed`, and a failure is `gone`, `noMove`, `notAMove`, `illegal`, `notOffered` or `outOfRange`. A `failed` answer has the failure and the same in words, as `message`.
- **`Asked`** is `{ gameId, revision, ply, fen }`. Its first two are those of a snapshot, so it is what the worker's `play` takes as what a move is meant for.
- **In the core**, `Session::offered()` gives what the engine said it can be set to, and the fixture tests write a fourth file.
- **`sessions.tsv`** is the five recorded conversations that say what the caller did, with what a session answered to each line: 295 lines in, 287 answers. The core writes it and checks it, as it does `games.tsv`.

Decisions of this step:

- **What a caller hands over may leave parts out, and what comes back has `null`.** `{ limit: { depth: 12 } }` is a whole request. The unions have `null` too, which napi-rs gives a tagged union only when told to.
- **The game is handed over as a `ChessDown`.** The request is about the game as it stood, and the game may go on at once.
- **A number that is no whole number is thrown, with its name**, a time in milliseconds included. The server's `moveTimeMs` is fractional, so it rounds first.
- **A limit that ends no search is thrown** where it is passed, as a start numbered 1200 is. A request the engine cannot be set for is an answer, and not thrown.
- **An empty path to tablebases is no tablebases.**
- **Counts cross as JS numbers.** They are exact to 9,007,199,254,740,991, which is more nodes than a search reaches.
- **The reader and the writer are not bound on their own.** A session is how they are reached. They can be added if something wants the lines themselves.

What the tests settle:

- **Every runtime comes to every line of `sessions.tsv`**: the addon, the WASI fallback, and both builds of the wasm package. Each line's answers are written as text the way the core writes them, and compared as text.
- **The file is what the core says it is.** Lines written by hand from the recordings are in it, and it replays from nothing but its own lines.
- **Each shape once by hand**, as a whole object: the greeting with its options, a search's progress and what was found, a game that is over, a request taken back, an engine gone, each kind of failure, and each thing a caller can get wrong.
- **A session and the function say the same** of whether options fit.

Counts: 214 tests in the core, 3 of them new. 86 for the addon, 22 new. 10 for the WASI fallback, 2 new. 37 for the wasm package, 4 new. The three type checks, the lint and the formatter are clean, but for `workup.ts`, which was not mine to format.

I broke the binding on purpose 36 ways, building and testing each. 34 were caught. Two were not: a count that was a fraction, and one below nought, were still thrown, but for another reason, and the test only looked for a throw. It now looks for what the error says, and both are caught. Two breaks of the core's addition were caught as well.

The dependencies as bumped gave no trouble. The CLI at 3.13 writes the same loader and declarations as before for what was already there, and the WASI and wasm builds run under the new `emnapi`.

Not done in this step:

- **The READMEs do not mention a session yet.** That goes with step 5, when there is something that holds an engine to show it with.
- **Node 24 in a container was not run again.** The new tests use nothing the old ones did not.

### Step 5, what holds an engine (2026-12-24)

Written test first. Both are built, tested with no engine, and tried against Stockfish 19 itself. Nothing is committed.

- **For Node, `Engine`**, in `crates/chessdown-node/engine/engine.ts`, built to `dist/engine.js` and reached as `@d0paminedriven/chessdown/engine`. It starts a program, greets it, and has the conversation with a `Session`.
  - `new Engine({ command, args, greetingTimeoutMs, silenceTimeoutMs })`. With no command it runs what `CHESSDOWN_ENGINE` names, and otherwise `stockfish` from the path. A `.js` file is run with this Node, which is how Stockfish built as WebAssembly comes.
  - `engine.ready` resolves with the engine's name and what it can be set to.
  - `engine.ask(game, ask, { onProgress, signal })` resolves with the answer and what it was asked about, or `null` for a position the game does not have.
  - `engine.fitOptions(options)` and `engine.close()`.
- **For a page, `Engine`**, in the wasm package's `src/engine.ts`, reached as `@d0paminedriven/chessdown-wasm/engine`. It holds the engine's worker and asks about the game a `ChessWorker` holds: `new Engine(chess, url)`, then the same verbs, with `ask(ask, …)` taking no game.
- **The conversation on a page is kept in the chess worker**, beside the game. `chess.session` is its verbs, each answered by a promise. The page's `Engine` hands it each line the engine's worker writes and does what comes of it.

Decisions of this step:

- **The main package has a map of entries now.** `/engine` needs one, and so does the built file naming the binding by the package's own name. Only `.`, `./engine` and `./package.json` can be imported from it.
- **That the engine is gone is an answer.** A program that would not start, one that ended, one that did not say who it is within 20 seconds, and one that wrote nothing for as long as the caller allows with an answer owed, all fail what waits and what is asked after. The wait on silence is off unless a caller sets it: a deep search is quiet for a long time.
- **A request is taken back with an `AbortSignal`.** It is then answered as cancelled.
- **What a caller got wrong is thrown in Node, where it is passed, and refuses the promise on a page**, as the chess worker's other verbs do.
- **A chess worker has one engine at a time.** A new one begins the conversation again.
- **`ChessWorker` says when it has ended**, in `closed`. A request waiting on an engine is owed something the chess worker would say later, and had no other way to hear that it would not.

What the tests settle:

- **Through a real pipe, an engine is told what the recording says, to the letter.** A stand-in program writes what Stockfish wrote and ends if it is sent any other line. Two recorded conversations are had again with it, and what the caller is told is what `sessions.tsv` has.
- **On a page in Chrome, the same**, with a stand-in worker, held against what the build tells a caller in Node.
- **Each way an engine can be gone**: no such program, a program that ends, one that says nothing, one that stalls, a worker that fails, a worker that is not there, and a chess worker ended under it.
- **An idle engine is not taken for a silent one.**
- **An engine's move is played on the game it was asked about and no other**: `chess.play(best.uci, answered.asked)` plays, and a second move meant for the same state is late.
- **What the packages ship is what their files reach for.** A new test reads every built file's imports.

Tried against Stockfish 19, by two tests that run only where a host names an engine and so never on a runner:

- **In Node**, with `CHESSDOWN_ENGINE`: its name and Chess960, a search to a depth with every line legal, a mate, two limits ending at the first, a search taken back, a setting it refuses, and a game that is over. Seven checks, in under a second.
- **On a page in Chrome**, with `CHESSDOWN_ENGINE_WORKER`: the same engine as a worker, a search to a depth, a search taken back, and its move played on the game.

Counts: 96 for the addon, 10 of them new. 42 for the wasm package, 5 new, one of which is the live one and is skipped with no engine named. The core's 214 and the WASI fallback's 10 are as they were. Four type checks, the lint and the formatter are clean, but for `workup.ts`.

I broke the Node `Engine` on purpose 16 ways and the page's side 12 ways. One got through: an idle engine watched for silence. It has a test now. Nine of the page's breaks were caught by the page never finishing, which a test sees as a wait that runs out.

Two things the work turned up, both mine and both fixed before they shipped:

- **The built declarations reached for a file the package does not ship.** A return type left to be worked out was written out as the whole shape of the build's types, with a copy of their file beside it. The public verbs now name what they give, and the new test would have caught it.
- **A request waited for ever if the chess worker was ended under it.** That is what `closed` is for.

Not done in this step:

- **CI's publish step is changed and has not run.** It now builds `dist/engine.js` before it publishes the main package, and lists what would go out on every run. The wasm package needs nothing: its built files are already taken as they are.
- **The main package's README says nothing of `Engine`.** It is one line, and yours. The wasm package's README has the page's.
- **The app is not switched.** That is yours to call.
- **Whether the greeting's clock is stopped once the engine is named has no test.** One would turn on how long Node takes to start, which a slow runner changes.

## Decided again (2026-12-24, after step 5)

Decision 1 is reversed. Step 5 shipped a hand-written TypeScript `Engine` in the main package, and that is not what a package here is.

- **A package is Rust, output by napi.** Hand-written TypeScript is shipped only where it is a workaround for WebAssembly, as the wasm package's worker client is. What is not Rust is the consumer's to write.
- **The engine is a superset package, `chessdown-stocked`**, beside `chessdown` and `chessdown-wasm`, as `pdfdown-ocr` is beside `pdfdown` and `pdfdown-wasm`. It is native only, since WebAssembly starts no program.

### Step 5 again, as it is to be built

Mirrors AssetDown's `pdfdown-ocr`, read on the day:

1. **A crate `crates/chessdown-stocked`**: what holds an engine, in Rust and with no Node in it. It starts the program, reads it on a thread, and has the conversation with the core's `Session`.
2. **A feature on the binding crate**: `stocked = ["dep:chessdown-stocked"]`. Behind it, an `Engine` class that napi outputs.
3. **A package folder `crates/chessdown-node/stocked/`** with its own manifest: `@d0paminedriven/chessdown-stocked`, binary `chessdown-node-stocked`, native targets only. Built with `napi build --features stocked --package-json-path stocked/package.json --output-dir stocked`. It is everything the base package is, and the engine.
4. **CI**: a build job, a test job and a publish job for it, beside the base package's, released by the same commit at the same version.

What stays as built:

- The core, `Session`, `fitOptions` and their binding, in all three packages.
- `sessions.tsv`, the stand-in engine, and the live test against Stockfish.
- `chess.session` on the page's `ChessWorker`, which is how a page reaches the Rust session in the worker.

What goes:

- `engine/engine.ts`, the main package's map of entries and its tsdown build, and the change to CI's publish step.
- The page's `Engine` class in the wasm package, with its entry. Holding a page's engine worker is the consumer's. Its Chrome test is kept as a test of `chess.session`, with the pipe written in the test as a consumer would write it.

Decided since: the crate is named `chessdown-engine`, and `chessdown-stocked` is built for every target the base package has but WebAssembly.

### Step 5 again, as built (2026-12-24)

Written test first. Nothing is committed.

- **`crates/chessdown-engine`**: `Engine`, in Rust and with no Node in it. It starts the program, reads it on a thread of its own, watches the clock on another, and has the conversation with the core's `Session`.
  - `Engine::start(settings, sink)`: the sink is told who the engine is, and that it is gone.
  - `ask(request, hears)`: `hears` is told each scored line of the search and then the answer. `cancel`, `fit`, `gone`, `close`.
  - `command(named, node)` finds the engine to run: what was named, and otherwise `stockfish`. A `.js` file is run with Node.
- **The feature `stocked` on the binding crate**, and behind it `src/stocked.rs`: the class `Engine` that napi outputs.
  - `new Engine(settings?)`, `ready()`, `ask(game, ask, onProgress?, signal?)`, `fitOptions(options)`, `close()`, and `Engine.command(named?)`.
  - Its promises are settled from the engine's thread. Every verb takes the engine as it is, so it can be asked again while its promises are out.
- **`crates/chessdown-node/stocked/`**: the package `@d0paminedriven/chessdown-stocked`, with its own manifest, the binary `chessdown-node-stocked`, and the base package's twelve native targets. Built with `yarn build:superset`, tested with `yarn test:stocked`.
- **CI**: the build action builds the package with an engine beside the base package, for native targets, and uploads it. The test action tests it. `ci/publish-stocked` and a `publish-stocked` job publish it by the base package's commit. FreeBSD builds both.
- **The wasm package** has no `Engine` class now. It keeps `chess.session` and `chess.closed`.

Taken out: `engine/engine.ts`, the main package's map of entries and its tsdown build, the change to `ci/publish`, and `wasm/src/engine.ts` with its entry.

Decisions of this part:

- **The stand-in for the crate's own tests is a Rust program**, a binary of the crate that no build of the package includes. The crate's tests need no Node.
- **`ask` takes its callback and its signal as two arguments**, and not in one object, which is what napi types without help.
- **A request is taken back with an `AbortSignal`**, and there is no `cancel` on the class: `ask` gives a promise and not the request's number.
- **`close()` returns when the program has ended**, and is not a promise. It takes as long as ending a program does.
- **An engine that is never closed ends with the program that started it.** Nothing but a promise that is out keeps Node running.

What the tests settle:

- **In Rust, with a Rust stand-in**: two recorded conversations had again through a real pipe, to the letter, and each way an engine can be gone. Also that an engine that has named itself is no longer timed for it, which the TypeScript version could not be held to, since Node takes too long to start to time it against.
- **A program that will not end is ended.** The stand-in has a way of staying whatever becomes of its pipe.
- **From Node, the generated class**: the same two conversations, a request taken back by its signal, and each way an engine can be gone.
- **The package with an engine is everything the base package is**: it comes to every line of `games.tsv` and `sessions.tsv`.
- **A plain script that awaits an answer is kept running until it has it**, and then ends by itself, closed or not, with no engine left behind.
- **On a page**, the conversations are had again through `chess.session` with the pipe written in the test, as a page would write it.

Tried against Stockfish 19, where an engine is named: seven checks of the generated class in Node, and the conversation on a page in Chrome.

Counts: 214 in the core. 12 in `chessdown-engine`. 86 for the base package and 12 for the package with an engine. 10 for the WASI fallback. 41 for the wasm package, and one more that is the live one.

I broke the Rust that holds an engine on purpose 17 ways, and the class 12 ways. Three of the first got through, and each has a test now: a greeting still timed once the engine is named, a caller kept after its answer, and a program left running when the engine is lost. A fourth was no break: it took out a check the session already makes, so the check is gone. All 12 of the class's were caught.

Not done:

- **CI has not run.** The four changed files parse, and nothing more is known of them.
- **`version.sh` does not know the new crate or the new package.** It is yours, and both have a version that has to move with the rest.
- **The main package's README says nothing of any of this.** The wasm package's and the new package's do.
