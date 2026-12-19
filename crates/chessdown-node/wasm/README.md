# @d0paminedriven/chessdown-wasm

[![CI](https://github.com/DopamineDriven/chessdown/actions/workflows/chessdown-node.yml/badge.svg?branch=main)](https://github.com/DopamineDriven/chessdown/actions/workflows/chessdown-node.yml)

Chess960 as WebAssembly: any of the 960 starts by its number, the legal moves of every position, each move as an engine writes it and as a person does, a game that can be stepped back through and forward again, how it ended, and the game as a PGN.

It is [`@d0paminedriven/chessdown`](https://www.npmjs.com/package/@d0paminedriven/chessdown) with no native addon behind it: the same Rust code, built to run in Node, on a page, and in a worker runtime. Reach for it when the code has to run somewhere a native addon cannot, or when you want the same build on every machine. In Node alone, the main package loads a native addon where there is one and falls back to WebAssembly where there is not.

```sh
npm install @d0paminedriven/chessdown-wasm
yarn add @d0paminedriven/chessdown-wasm
pnpm add @d0paminedriven/chessdown-wasm
```

node &ge; 24. There is nothing else to install, and no flag to pass.

## Which entry to import

| Import                                      | What it is                                                                              | Where it runs                                  |
| ------------------------------------------- | --------------------------------------------------------------------------------------- | ---------------------------------------------- |
| `@d0paminedriven/chessdown-wasm`            | In Node, the build with threads. To a bundler building for a browser, the build without | Node; a page (see the limits below)            |
| `@d0paminedriven/chessdown-wasm/worker`     | One game in a Web Worker of its own, each verb answering by a promise                   | A page. This is the one to use in a browser    |
| `@d0paminedriven/chessdown-wasm/threads`    | The build with threads                                                                  | Node, and a page that is cross-origin isolated |
| `@d0paminedriven/chessdown-wasm/threadless` | The build without threads                                                               | Anywhere WebAssembly runs                      |
| `@d0paminedriven/chessdown-wasm/workerd`    | The build without threads, started from a module you compiled                           | A worker runtime such as Cloudflare Workers    |

Every entry says which build it is in `__napiBindingTarget`: `"wasm32-wasi"` with threads, `"wasm32-wasip1"` without. It is never `"native"`.

## In Node

```ts
import {
  ChessDown,
  __napiBindingTarget
} from "@d0paminedriven/chessdown-wasm";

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
game.pgn([{ name: "White", value: "Ada" }]);
__napiBindingTarget; // "wasm32-wasi"
```

A castle is the king's square and then its rook's, as a Chess960 engine writes one: `g1h1`. The move's `kind` says where the king and the rook each land, wherever they started.

## On a page

```ts
import { ChessWorker } from "@d0paminedriven/chessdown-wasm/worker";

const chess = new ChessWorker();

let game = await chess.start(518); // a snapshot: the game as it stands
game.gameId; // which game this is
game.revision; // which state of it

const played = await chess.play("e2e4");
if (played.type === "played") game = played.snapshot;

// An engine was asked about `game`, and answers some time later. Its move is played only
// if the worker still has that game in that state.
const reply = await chess.play(bestMove, game);
if (reply.type === "rejected" && reply.reason === "stale") {
  // The game moved on, or another was begun. Nothing was played.
}

chess.terminate();
```

- **The worker holds one game.** `start` and `fromFen` begin one in the place of whatever game was there, and give its first snapshot. `play`, `undo`, `redo`, `snapshot`, `inspect`, `pgn`, `line`, `perft`, and `perftAsync` are asked of that game. Asked before a game has begun, they reject.
- **The verbs are the build's own**, by the same names and with the same answers, each as a promise. Code that awaits the build's answers runs on the worker.
- **Every snapshot says which game it is of, and which state.** Each game is named as it begins, in `gameId`, and `revision` goes up by one each time a move is played, taken back, or put back.
- **`play` takes what the move is meant for.** Give it the snapshot the move was decided on, or just that snapshot's `gameId` and `revision`. If the worker's game is not that game in that state, the answer is `{ type: "rejected", reason: "stale" }` and nothing is played. With nothing given, the move is played on the game there is.
- **The page stays free.** The work is done in the worker, and the page's own thread is not held.
- **No isolation is needed.** The page does not have to be cross-origin isolated, and the server needs no special headers. It does not even have to call the `.wasm` file `application/wasm`.
- **`chess.ready`** resolves with the build's name once the worker can answer, and rejects with the reason if it could not start. Awaiting it is optional: a call made before then is answered once the worker is ready.
- **Calls are answered in the order they were made**, so snapshots reach the page in the order of their revisions.
- **`chess.terminate()`** ends the worker and gives its memory back, which is the only way WebAssembly memory is ever given back. Calls still waiting, and any made after, are rejected.
- **Memory** starts at 64 MiB and grows as it is needed.

The worker is two files, `dist/worker.js` and `dist/worker.wasm`, and is found beside the client that starts it. If your setup serves them from somewhere else, put the two in one folder and say where the script is:

```ts
const chess = new ChessWorker("/workers/chessdown/worker.js");
```

`startFen` and `scharnaglOf`, which are asked about no game, are on the worker too, so a page that has the worker needs no second copy of the build on its own thread.

### Without the worker

Importing `@d0paminedriven/chessdown-wasm` on a page, through a bundler that honors the `browser` condition, gives the build without threads on the page's own thread, with `ChessDown` itself and every verb answering at once. It works, with two limits:

- the page is held while a verb runs, which a move is too short to notice and a deep `perft` is not; and
- memory starts at 250 MiB.

The worker has neither.

## In a worker runtime

```ts
import wasmModule from "@d0paminedriven/chessdown-wasm/wasm.wasm";
import { instantiate } from "@d0paminedriven/chessdown-wasm/workerd";

const chess = await instantiate(wasmModule);

const game = chess.ChessDown.start(518);
game.play("e2e4");
```

This entry takes a `WebAssembly.Module` and reads no file, which is what a runtime that hands modules over at build time wants. Memory starts at 64 MiB.

## The verbs

| Verb                                         | Gives                                                                                                                                                     |
| -------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ChessDown.start(id)`, `ChessDown.fromFen()` | A game, from one of the 960 starts or from any position. A FEN's rights to castle may be spelled `HAha`, by the files of their rooks, or `KQkq`           |
| `play(uci)`                                  | The game after the move, or why it was not played. A move is two squares, and the letter of what a pawn becomes: `e2e4`, `a7a8q`, and `g1h1` for a castle |
| `undo()`, `redo()`                           | The game with its last move taken back, or put back                                                                                                       |
| `snapshot()`                                 | The game as it stands: its start, the moves that stand, the position reached with every legal move, and whether it has ended and how                      |
| `inspect(ply)`                               | Any earlier position of the game, with its legal moves and the move that gave it. The game is not changed                                                 |
| `pgn(tags)`                                  | The game as a PGN, with its variant and its start, so that it can be replayed                                                                             |
| `line(moves)`                                | A line of moves from where the game stands, each told in full and none played: how an engine's line is shown                                              |
| `perft(depth)`                               | How many ways the game can go on for so many moves: how one build's moves are checked against another's                                                   |
| `startFen(id)`, `scharnaglOf(fen)`           | The position of a start by its number, and the number of the start a position is                                                                          |

`line` and `perft` are functions of the package as well as verbs of a game: the functions take the position to be asked about, as a FEN, where a game answers about the position it has reached. `startFen` and `scharnaglOf` are functions of the package and verbs of the class, and the same either way. `perft` has a twin, `perftAsync`, that returns a promise.

A game ends by itself at a mate, a stalemate, a position nobody can win, a position standing for the fifth time, and seventy-five moves by each side without a capture or a pawn move. A position that has stood three times, and fifty such moves, end nothing: `repetitions` and `halfmoveClock` in a snapshot say when a player may claim a draw.

## What has been tried

The tests run both builds in Node, by the names above, and run the worker on a page in Chrome. Each is held to the same scripted games, line for line, and the worker's answers on the page are held against what the same build gives in Node.

Not yet tried: Firefox and Safari, a bundler's own handling of the worker's file, the build with threads on a page, and the `workerd` entry inside a worker runtime (it is tested in Node).

## Size

The package is about 0.5 MB packed. Each build is about 0.3 MB, 0.1 MB gzipped. The build without threads is in the package twice (once for the worker), and the worker's script is 0.5 MB, 90 kB gzipped.

## License

MIT
