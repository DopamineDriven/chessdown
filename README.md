# chessdown

Chess960 in Rust: the rules, the record of a game, and the conversation with a chess engine, published to npm as a native Node addon with a WebAssembly build beside it.

The rules are a library that knows nothing about Node. A `-node` crate binds it and is the npm packages.

## npm packages

All need Node 24 or later.

| Package                                                                                                | What it is                                                                                                            | Main exports                          | Built from                                                       |
| ------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------- | ------------------------------------- | ---------------------------------------------------------------- |
| [`@d0paminedriven/chessdown`](https://www.npmjs.com/package/@d0paminedriven/chessdown)                 | Any of the 960 starts, legal moves, a game that can be stepped through, its PGN, and the conversation with an engine  | `ChessDown`, `Session`                | [`crates/chessdown-node`](crates/chessdown-node)                 |
| [`@d0paminedriven/chessdown-stocked`](https://www.npmjs.com/package/@d0paminedriven/chessdown-stocked) | Everything chessdown has, plus an engine run as a program. Needs an engine such as Stockfish on the host. Native only | `ChessDown`, `Session`, `Engine`      | [`crates/chessdown-node/stocked`](crates/chessdown-node/stocked) |
| [`@d0paminedriven/chessdown-wasm`](https://www.npmjs.com/package/@d0paminedriven/chessdown-wasm)       | The same Rust as WebAssembly, for Node, a page and a worker runtime, with one game in a Web Worker of its own         | `ChessDown`, `Session`, `ChessWorker` | [`crates/chessdown-node/wasm`](crates/chessdown-node/wasm)       |

A move that cannot be played is an answer and not an error, and so is an engine that is gone. What is thrown is a caller's mistake, such as a start numbered 1200.

## Crates

| Crate                                         | What it does                                                                                                                                                             | Uses                            |
| --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------- |
| [`chessdown`](crates/chessdown)               | The rules of Chess960, FEN, moves and their notation, a game with undo and redo, PGN, and UCI as text with a `Session` that keeps a conversation with an engine in order |                                 |
| [`chessdown-engine`](crates/chessdown-engine) | Holds an engine: starts the program, reads it on a thread, and has the conversation with it                                                                              | `chessdown`                     |
| [`chessdown-node`](crates/chessdown-node)     | The binding. Builds all three packages: the base one, the one with an engine behind its `stocked` feature, and the WebAssembly one                                       | `chessdown`, `chessdown-engine` |

### How they fit together

Each arrow reads "is built on".

```text
chessdown-node  ─────────────────────→  chessdown
chessdown-node  →  chessdown-engine  →  chessdown     with the feature `stocked`
```

`chessdown` and its `Session` start no program, read no pipe and have no clock, so they are the same on every target. `chessdown-engine` starts a program, which WebAssembly cannot do, so the package built with it is for native targets alone. On a page, or anywhere else a native addon cannot run, a caller holds its own engine and has the same conversation with a `Session`.

## Layout

```text
crates/
├─ chessdown/           the library: rules, record, notation, UCI, session
├─ chessdown-engine/    what holds an engine
└─ chessdown-node/      the binding: the npm packages
   ├─ src/              what JavaScript sees
   ├─ __test__/         node:test specs and the fixtures every runtime replays
   ├─ stocked/          the package with an engine: its manifest and its tests
   ├─ wasm/             the WebAssembly package: its manifest, its worker and its tests
   └─ ci/               composite actions, and the target matrix read from package.json
.github/workflows/      one thin workflow
BRAINSTORM/             plans
```

## Working here

You need Rust (edition 2024, 1.100.0 or later), Node 24 or later, and Yarn 4.

```sh
# Rust: all three crates
cargo test --workspace

# The packages
cd crates/chessdown-node
yarn install
yarn build             # the native addon, with index.js and index.d.ts
yarn test
yarn build:superset    # the package with an engine, into stocked/
yarn test:stocked
yarn build:wasm        # the WebAssembly fallback of the base package
yarn test:wasi
yarn build:wasm-package
yarn test:wasm         # runs the worker on a page in the Chrome on this machine
```

`index.js`, `browser.js` and the WASI loader files are generated by the build and are not in git, so a package cannot be imported until its build has run. `index.d.ts` is generated too, and is kept in git so that a change to a package's types shows in a diff.

### Fixtures

The Rust core writes down what it does, and every runtime replays the same files: scripted games in `games.tsv`, the 960 starts in `starts.tsv`, and conversations with an engine in `sessions.tsv`. They are written again with `CHESSDOWN_WRITE_FIXTURES=1 cargo test -p chessdown fixtures`, and the same tests fail when a committed file is no longer what the core gives.

### Engines

No test runs an engine, and none is installed here. What Stockfish 19 wrote was recorded once, in `stockfish.txt`, and stand-ins write it again: a small program for the tests of what holds an engine, and a worker for the tests on a page. Each refuses a line the recording says Stockfish was not sent.

Two tests ask a real engine, and run only where one is named:

```sh
# The package with an engine, in Node: a program, or a .js file that is run with Node
CHESSDOWN_ENGINE=/path/to/stockfish yarn tsx --test stocked/__test__/engine-live.spec.ts

# The conversation on a page, in Chrome: the file of a worker that speaks UCI
CHESSDOWN_ENGINE_WORKER=/path/to/stockfish.js yarn tsx --test wasm/__test__/browser.spec.ts
```

With nothing named, as on every runner that builds the packages, both say so and pass.

## Releases

`./version.sh chessdown <version>` sets the version in every file that states it. A commit to `main` titled `chessdown@<version>`, with that version in the manifests, publishes all three packages. Any other commit builds and tests and publishes nothing.

## License

MIT
