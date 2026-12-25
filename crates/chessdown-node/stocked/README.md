# @d0paminedriven/chessdown-stocked

[![CI](https://github.com/DopamineDriven/chessdown/actions/workflows/chessdown-node.yml/badge.svg?branch=main)](https://github.com/DopamineDriven/chessdown/actions/workflows/chessdown-node.yml)

Rust-powered Chess960 for Node.js with a chess engine run beside it. A superset of [`@d0paminedriven/chessdown`](https://www.npmjs.com/package/@d0paminedriven/chessdown): any of the 960 starts, the legal moves of every position, a game that can be stepped through, its PGN, and the conversation with an engine as a `Session`. What it adds is `Engine`, which runs an engine such as Stockfish as a program of its own and has that conversation with it.

**System requirement:** an engine that speaks UCI and plays Chess960, such as [Stockfish](https://stockfishchess.org), installed on the host.

```sh
npm install @d0paminedriven/chessdown-stocked
yarn add @d0paminedriven/chessdown-stocked
pnpm add @d0paminedriven/chessdown-stocked
```

node &ge; 24. The package is an ES module. It holds no engine and no engine's file.

It is a native addon and nothing else. A program cannot be started from WebAssembly, so there is no WebAssembly build of it: where one is needed, [`@d0paminedriven/chessdown-wasm`](https://www.npmjs.com/package/@d0paminedriven/chessdown-wasm) has the conversation, and the caller holds the engine.

## An engine

```ts
import { ChessDown, Engine } from "@d0paminedriven/chessdown-stocked";

const engine = new Engine(); // CHESSDOWN_ENGINE, or `stockfish` from the path
const { name, options } = await engine.ready(); // who it is, and what it can be set to

const game = ChessDown.start(518);
const answered = await engine.ask(
  game,
  { gameId: "a-game", limit: { depth: 14, moveTimeMs: 2000 } },
  ({ analysis }) => show(analysis.evaluation)
);
if (answered?.answer.type === "found") {
  const { best, line, evaluation, depth } = answered.answer.analysis;
}

engine.close();
```

- **Which engine.** `new Engine({ command, args })` runs that program. With nothing given it runs what the environment's `CHESSDOWN_ENGINE` names, and otherwise `stockfish` wherever the path finds it. A file of JavaScript, which is how Stockfish built as WebAssembly comes, is run with Node. `Engine.command()` says what would be run.
- **`ready()`** resolves with the engine's name, its author and what it can be set to. It rejects if the engine is gone before it has said.
- **`ask(game, ask, onProgress, signal)`** resolves with the answer and what it was asked about, or with `null` for a position the game does not have. The game may go on at once: the request is about the game as it stood.
- **One position is searched at a time.** Requests wait their turn in the order they were asked. To have only the latest, take the one before it back: give `ask` an `AbortSignal`, and abort it.
- **Every request is answered once**, and the answer says what it was asked about: the game's name as the caller gave it, the game's `revision`, the `ply` and the position.
- **An answer is one of four.** `found`, with the engine's name and what it found. `over`, for a game that has ended, with the engine not asked. `cancelled`, for a request taken back. `failed`, with why, and the same in words.
- **That the engine is gone is an answer, and is not thrown.** A program that would not start, one that ended, one that did not say who it is within `greetingTimeoutMs` (20 seconds unless you say), and one that wrote nothing for `silenceTimeoutMs` with an answer owed (no limit unless you say) all fail whatever waits, and whatever is asked after.
- **What is found is told from White's side**, whoever is to move: `evaluation` is `{ type: "centipawns", value }` or `{ type: "mate", winner, moves }`, and `odds` are White's, a draw's and Black's in thousandths. `best` and each move of `line` are told in full, with their notation.
- **A limit is a depth, a count of nodes and a time, any of them together**, and the search ends at the first it reaches. `analysis.depth` is how deep it got, which is how a search that reached its depth is told from one cut short. A limit with nothing in it, or with a nought in it, is thrown: an engine searches until stopped on one.
- **An engine is set only to what it says it can be set to.** `engine.fitOptions(options)` gives `null`, or the first thing wrong. A request for a setting the engine does not have, or a value it does not take, fails naming the option, and the engine is sent nothing of it.
- **`UCI_Chess960` is always on.** An engine that does not offer it is asked nothing.
- **`close()`** ends the program and returns when it has ended. An engine that is never closed ends with the program that started it.
- **Nothing is held.** The engine is read on a thread of its own, and every answer is a promise.

## Supported platforms

Prebuilt native addons for:

| Platform | Architectures                              |
| -------- | ------------------------------------------ |
| macOS    | arm64                                      |
| Linux    | x64 and arm64, glibc and musl; armv7 glibc |
| Windows  | x64, ia32, arm64                           |
| FreeBSD  | x64                                        |
| Android  | arm64, armv7                               |

That is every platform the base package has a native addon for. There is no WebAssembly fallback.

## Relationship to `@d0paminedriven/chessdown`

This package is a strict superset: `ChessDown`, `Session`, `fitOptions` and every function of the base package are here, by the same names and with the same answers, and are held to the same fixtures. Install this one in place of the base package, and not beside it, where an engine is wanted.

## What has been tried

The tests run no engine. A stand-in program writes what Stockfish 19 wrote in conversations recorded once, and ends if it is sent a line Stockfish was not sent. Through it, `Engine` has recorded conversations again line for line, and is held to each way an engine can be gone.

Stockfish 19 itself has been asked on one machine, built as WebAssembly and run under Node: its name, a search to a depth with every line of it legal, a mate, two limits ending at the first reached, a search taken back, a setting it refuses, and a game that is over. That test runs only where a host names an engine, so it is no part of what every build is held to.

Not yet tried: Stockfish as a native program, and any engine other than Stockfish.

## License

MIT
