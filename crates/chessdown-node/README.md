# @d0paminedriven/chessdown

[![CI](https://github.com/DopamineDriven/chessdown/actions/workflows/chessdown-node.yml/badge.svg?branch=main)](https://github.com/DopamineDriven/chessdown/actions/workflows/chessdown-node.yml)

Rust-powered Chess960 for Node.js via [napi-rs](https://napi.rs): any of the 960 starts by its number, the legal moves of every position, each move as an engine writes it and as a person does, a game that can be stepped back through and forward again, how it ended, the game as a PGN, and the conversation with a chess engine.

Ordinary chess is start 518, and is played by the same rules.

Two packages are built from the same Rust:

- [`@d0paminedriven/chessdown-stocked`](https://www.npmjs.com/package/@d0paminedriven/chessdown-stocked) is everything here, plus `Engine`, which runs an engine such as Stockfish as a program and talks to it.
- [`@d0paminedriven/chessdown-wasm`](https://www.npmjs.com/package/@d0paminedriven/chessdown-wasm) is everything here as WebAssembly, for a page, a worker runtime, or the same build on every machine.

## Install

```sh
npm install @d0paminedriven/chessdown
yarn add @d0paminedriven/chessdown
pnpm add @d0paminedriven/chessdown
```

node &ge; 24. The package is an ES module.

## A game

```ts
import { ChessDown } from "@d0paminedriven/chessdown";

const game = ChessDown.start(518); // ordinary chess; any number from 0 to 959

const played = game.play("e2e4");
if (played.type === "played") {
  played.snapshot.live.fen; // the position after the move
  played.snapshot.live.legalMoves; // each with its notation and its squares
} else {
  played.reason; // "illegal", "malformed" or "gameOver": an answer, and nothing thrown
}

game.undo(); // one move back; the right to castle comes back with it
game.redo();
game.inspect(0); // any earlier position, and the game is left where it is
game.snapshot().status; // { type: "ongoing" }, a checkmate and its winner, or a draw and why
game.pgn([{ name: "White", value: "Ada" }]);
```

- **A castle is the king's square and then its rook's**, as a Chess960 engine writes one: `g1h1`. The move's `kind` says where the king and the rook each land, wherever they started.
- **A FEN's rights to castle are read however they are spelled**: `HAha`, by the files of their rooks, or `KQkq`. They are written by the files of their rooks.
- **A move that cannot be played is an answer**, and says why. What is thrown is a caller's mistake: a start numbered 1200, a FEN that holds no position, a depth that is no whole number.
- **A snapshot is the whole game as it stands**: its start, the moves that stand, the position reached with every legal move, whether a move can be taken back or put back, and what has come of it. `revision` goes up by one each time the game changes, so two snapshots with the same number are of the same game.
- **Something that may be missing is `null`**, and a thing that is one of several shapes says which in `type`.

## The verbs

| Verb                                         | Gives                                                                                                                                                     |
| -------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ChessDown.start(id)`, `ChessDown.fromFen()` | A game, from one of the 960 starts or from any position                                                                                                   |
| `play(uci)`                                  | The game after the move, or why it was not played. A move is two squares, and the letter of what a pawn becomes: `e2e4`, `a7a8q`, and `g1h1` for a castle |
| `undo()`, `redo()`                           | The game with its last move taken back, or put back                                                                                                       |
| `snapshot()`                                 | The game as it stands                                                                                                                                     |
| `inspect(ply)`                               | Any earlier position of the game, with its legal moves and the move that gave it. The game is not changed                                                 |
| `pgn(tags)`                                  | The game as a PGN, with its variant and its start, so that it can be replayed                                                                             |
| `line(moves)`                                | A line of moves from where the game stands, each told in full and none played: how an engine's line is shown                                              |
| `perft(depth)`, `perftAsync(depth)`          | How many ways the game can go on for so many moves: how one build's moves are checked against another's                                                   |
| `startFen(id)`, `scharnaglOf(fen)`           | The position of a start by its number, and the number of the start a position is                                                                          |
| `new Session()`                              | A conversation with one engine, with no engine in it                                                                                                      |
| `fitOptions(options, offered)`               | Whether an engine can be set as asked, by what it said it can be set to: `null`, or the first thing wrong                                                 |

What a function does, a class does too. `line`, `perft` and `perftAsync` are functions of the package as well as verbs of a game: the functions take the position to be asked about, as a FEN, where a game answers about the position it has reached. `startFen` and `scharnaglOf` are functions of the package and verbs of the class. `fitOptions` is a function of the package and a verb of a session, which answers about the engine it is talking to.

Everything answers at once. Only `perftAsync` returns a promise, since a deep count can take seconds, and it counts off the thread that asks.

A game ends by itself at a mate, a stalemate, a position nobody can win, a position standing for the fifth time, and seventy-five moves by each side without a capture or a pawn move. A position that has stood three times, and fifty such moves, end nothing: `repetitions` and `halfmoveClock` say when a player may claim a draw.

## An engine

An engine such as Stockfish is a program of its own, told things in lines and answering in lines when it gets to them. Something has to keep its place in that: what has been sent, what is still owed an answer, and whose answer a line is. `Session` is that, and nothing more. It starts no program and reads no pipe. It says what to send an engine, and what the engine's lines mean.

```ts
import { ChessDown, Session } from "@d0paminedriven/chessdown";

const session = new Session();
const game = ChessDown.start(518);

send(session.start()); // [{ type: "send", line: "uci" }]

const accepted = session.ask(game, {
  gameId: "a-game",
  limit: { depth: 14, moveTimeMs: 2000 }
});
if (accepted) send(accepted.outputs);

// For each line the engine writes:
for (const output of session.read(line)) {
  if (output.type === "send") write(output.line);
  if (output.type === "progress") show(output.analysis.evaluation);
  if (output.type === "answered") settle(output.request, output.answer);
}
```

Most callers do not write that. [`@d0paminedriven/chessdown-stocked`](https://www.npmjs.com/package/@d0paminedriven/chessdown-stocked) has `Engine`, which runs the program and has this conversation with it, and gives a promise for each answer. A session by itself is for a caller that holds its engine some other way, and it is the same on every target, WebAssembly included.

- **A session is told three things**, each as it happens: what a caller asks, with `ask` and `cancel`; each line the engine wrote, with `read`; and that the engine is gone, with `gone`. To each it answers with what to do: lines to send, in order, and what there is to tell the caller.
- **One position is searched at a time.** Requests wait their turn in the order they were asked. A search that is taken back is told to stop, and the next position waits for that search's best move.
- **Every request is answered once**, and the answer says what it was asked about: the game's name as the caller gave it, the game's `revision`, the `ply` and the position. An answer that comes late cannot be taken for one about a game that has moved on.
- **An answer is one of four.** `found`, with the engine's name and what it found. `over`, for a game that has ended, with the engine not asked. `cancelled`, for a request taken back. `failed`, with why, and the same in words.
- **What is found is told from White's side**, whoever is to move: `evaluation` is `{ type: "centipawns", value }` or `{ type: "mate", winner, moves }`, and `odds` are White's, a draw's and Black's in thousandths. `best` and each move of `line` are told in full, with their notation, as far as the line can be played.
- **A limit is a depth, a count of nodes and a time, any of them together**, and the search ends at the first it reaches. `analysis.depth` is how deep it got, which is how a search that reached its depth is told from one cut short. A limit with nothing in it, or with a nought in it, is thrown: an engine searches until stopped on one.
- **An engine is set only to what it says it can be set to.** A session hands that out when the engine is named, and `fitOptions` holds options against it. A request for a setting the engine does not have, or a value it does not take, fails naming the option, and the engine is sent nothing of it. An engine says nothing when it is sent such a value, so nothing else would notice.
- **`UCI_Chess960` is always on**, for ordinary chess as for any other start. An engine that does not offer it is asked nothing.

## Supported platforms

Prebuilt native addons for:

| Platform | Architectures                              |
| -------- | ------------------------------------------ |
| macOS    | arm64                                      |
| Linux    | x64 and arm64, glibc and musl; armv7 glibc |
| Windows  | x64, ia32, arm64                           |
| FreeBSD  | x64                                        |
| Android  | arm64, armv7                               |

Anywhere else in Node, the package falls back to a WebAssembly build of the same Rust, with the same verbs.

## What has been tried

The Rust core writes down scripted games, the 960 starts and conversations with an engine, and every build is held to the same files line for line: the native addon, the WebAssembly fallback, both builds of the WebAssembly package, and the worker on a page in Chrome.

The conversations with an engine were recorded once from Stockfish 19. No test runs an engine.

## License

MIT
