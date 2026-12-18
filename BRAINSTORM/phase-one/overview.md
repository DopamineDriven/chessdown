# ChessDown · Phase one

**ChessDown is a Rust library for Chess960.** The first release should let a
player choose any of the 960 starts, play a game, then step back through it.
Rust, Node.js and the browser should agree on the board, legal replies,
notation and result after every move. The design grew out of
[`apps/chess-v2`][app] in `portfolio-2025` and follows the way
[AssetDown][assetdown] packages Rust for JavaScript.

## It started with a broken lightbulb

In January 2025, [the original analysis client][socket] gave the chess app
move hints, continuations and a running evaluation over a WebSocket to
`chess-api.com`. Nearly two years later, clicking the lightbulb no longer
highlighted a move. The service accepted a connection and reported a queue,
but a test position went a full minute without a best move. A change to the
API contract was one hypothesis. We never confirmed it.

[The December 2026 fix][repair] moved analysis into the browser. Two local
Stockfish 19 workers share one WASM download. One plays at the selected skill
level (1, 6 or 12). The other analyzes at level 20 and depth 12. The
[score conversion][score] keeps the graph relative to White. For instance,
a score of −25 centipawns with Black to move reads as +0.25 for White.

The next question was whether the whole game could be Chess960. Stockfish
already supported it. [Game state][game] rebuilt history from `new Chess()`,
the [advantage chart][analysis] started at `DEFAULT_POSITION`, and
[the engine adapter][engine] asked `chess.js` to interpret each best move.
The installed `chess.js` 1.4.0 rejected the castling field in the example
below. Shuffling the back rank would have left all three assumptions in
place.

That's the reason for ChessDown. **Rust owns the rules and the game record.
Stockfish searches positions. The app owns the board and the interaction.**
ChessDown lives in its own repository so the same rules can serve a Node
program or a browser without taking a dependency on React or Stockfish.

## The first test is a castle

Load the following position using Shredder-FEN. The `H` gives White castling
rights with the rook on the h-file. Set `UCI_Chess960` to `true` in Stockfish.

```text
Before   4k3/8/8/8/8/8/8/6KR w H - 0 1
Move     g1h1
SAN      O-O
After    4k3/8/8/8/8/8/8/5RK1 b - - 1 1
```

The king is already on g1. The player selects the king on g1 and the rook on
h1. Only the rook moves, landing on f1. White loses the right to castle. The
hint should identify the king and rook, history should show `O-O`, and undo
should restore the right along with the pieces. [FIDE's Chess960 guidelines][fide]
cover this rook-only case, king-only castling, swapping the two pieces and
moving both.

We verified this example with the app's Stockfish build. A separate
`cozy-chess` experiment also reproduced it and round-tripped all 960 starts
through native Node and threadless WASM under Node. Those results give us
reference cases for ChessDown. The new rules implementation still has to
pass them.

## The YARGO workspace is up

YARGO pairs a [Cargo workspace][cargo] for Rust with a [Yarn workspace][yarn]
for JavaScript in the same repository. As of December 18, 2026, Cargo sees
both Rust crates. Yarn sees the root and the Node package. The manifests
target `0.1.0`. The Rust entry points contain only module comments, and
`crates/chessdown-node/wasm/` is still empty.

| Location                           | Responsibility                                                                                               |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| [`crates/chessdown`][core]         | Pure Rust rules, notation, position identity, game history and results                                       |
| [`crates/chessdown-node`][binding] | Thin napi-rs `cdylib` behind [`@d0paminedriven/chessdown`][node-pkg], with generated TypeScript declarations |
| `crates/chessdown-node/wasm/`      | Planned Yarn package `@d0paminedriven/chessdown-wasm`, built from the same binding crate                     |

### What belongs in Rust

- Generate each opening from its [Scharnagl ID][ids] (0–959) and store it
  with the game. ID 518 gives the familiar opening layout and makes a useful
  regression case. The app can choose which IDs to draw. All 960 use the
  same Chess960 rules.
- Represent occupancy with `u64` bitboards and keep the eligible rook file
  for each castling right. Generate legal moves, handle promotions and en
  passant, and reject an illegal move without changing the game.
- Keep the record needed for repetition, move counters, undo and redo.
  A FEN describes a position. It cannot tell us how often we've reached it.
  Use Shredder-FEN for positions, Chess960 UCI for engine moves, and SAN for
  display. A saved PGN needs the variant and starting position to replay.
- Keep `cozy-chess` as a development dependency for comparison. Use
  `proptest` for invariants and Criterion for benchmarks. The core already
  declares optional `serde` and `parallel` features. Follow
  [AudioDown's approach][rayon] to Rayon for substantial independent jobs,
  such as testing hundreds of positions. Keep ordinary moves sequential.

## What we take from AssetDown

[MimeDown's binding][mime-binding] is the closest precedent. Cargo builds the
core and the binding. Yarn packages the native addon and a separate WASM
distribution. Both expose the same Rust behavior. Keep JS value conversion,
error translation and generated declarations at the binding boundary.

### One game per browser worker

MimeDown's [worker protocol][protocol] derives its message types from the
generated bindings. Each call supplies the bytes it needs. A game has a
different lifetime. The proposed ChessDown worker keeps one Rust game alive
between calls. The page sends typed commands to start, play, undo, redo or
inspect the game.

```text
Board → ChessDown worker → Rust game → position snapshot → board
                                           ↓
                                 Stockfish analysis and opponent
```

Return the position, legal destinations, last move, turn and result together.
Give each snapshot a game ID and revision. The app can associate each
Stockfish search with the snapshot that prompted it. Only apply an opponent
reply to the matching live revision. Reviewing an earlier move should show
the hint for that position and leave the live game untouched.

### How the browser loads the game

Follow [MimeDown's exports][wasm-exports] and [tsdown build][wasm-build].
Ship a typed client for the page. Bundle the loader and runtime into
`dist/worker.js` and put `dist/worker.wasm` beside it. The [worker][worker]
loads the threadless `wasm32-wasip1` build so a page can use it without
cross-origin isolation. Keep `wasm32-wasip1-threads` available for compatible
hosts and test the Node WASI fallback separately.

The app already [copies these two files for MimeDown][copy]. It can resolve
`@d0paminedriven/chessdown-wasm/worker` the same way and serve the pair from
`/workers/chessdown/`. The two Stockfish workers keep their own assets.

The [Node package scripts][node-pkg] already define the intended build order.
`yarn build:chessdown` builds the native binding. Once the WASM workspace
exists, `yarn build:all:chessdown` adds the WASI fallback, both WASM builds
and the browser worker.

## How a change reaches npm

Follow [MimeDown's workflow][workflow] by keeping triggers and job
dependencies in `.github/workflows/chessdown-node.yml`. Put the steps for
setup, build, test and publish in composite actions beside the binding in
`crates/chessdown-node/ci/`. The proposed pipeline has four stages.

1. **Derive the build and test matrices from `napi.targets`** as
   [`ci/matrix.ts`][matrix] does. Fail on an unmapped target. Watch both
   crates, workspace manifests, lockfiles, shared configuration and CI files.
2. **Check the default core and optional features** with Rust tests and
   Clippy. Run formatting checks and Oxlint. Compare legal move sets with
   `cozy-chess` across all 960 starts. Use [Stockfish's perft cases][perft]
   to count legal move sequences at a given depth, including tricky castles.
3. **Run the same game fixtures across runtimes.** Test native artifacts on
   hosts or in containers, force the WASI fallback, and exercise both WASM
   builds and the browser worker. Follow [MimeDown's browser tests][browser]
   and type-check package imports against generated declarations. Inspect
   `npm pack --dry-run` and save the tested [WASM artifacts][wasm-ci] for
   publication.
4. **Release the two npm packages together.** [`version.sh`][version] still
   lists AssetDown packages. Adapt it to update both Cargo manifests and
   both npm manifests, then check all four versions agree before publishing.
   Follow the [native][publish] and [WASM][publish-wasm] actions. Only a push
   to `main` that passes CI and has an exact commit subject matching the
   version, such as `chessdown@0.1.0`, can publish. Pull requests and manual
   runs verify only. Publish the tested artifacts with provenance, using
   `next` for prereleases and `latest` for stable releases.

## How we'll know phase one works

Start a game by number, play from either side and review it from move zero.
Replay the same record through Rust, the native addon and the browser worker.
Every ply should produce the same legal moves, notation, castling rights and
result. Check that the rook-only castle above survives undo, redo and export.
Finally, restart while Stockfish is thinking. The new board should keep its
own history, hints and evaluation, and the previous opponent's reply should
never land on it.

[assetdown]: https://github.com/DopamineDriven/assetdown
[ids]: https://docs.rs/cozy-chess/latest/cozy_chess/struct.Board.html#method.chess960_startpos
[score]: https://github.com/DopamineDriven/portfolio-2025/blob/2310a6b87e13b9dbb1aff0cb83a11814d82dc593/apps/chess-v2/src/utils/stockfish-analysis.ts
[browser]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/wasm/__test__/browser.spec.ts
[app]: https://github.com/DopamineDriven/portfolio-2025/tree/2310a6b87e13b9dbb1aff0cb83a11814d82dc593/apps/chess-v2
[socket]: https://github.com/DopamineDriven/portfolio-2025/blob/1d4e6b001ffdcfa039e69fabc2e63e7f8921ed71/apps/chess-v2/src/hooks/use-chess-websocket.ts
[repair]: https://github.com/DopamineDriven/portfolio-2025/commit/2310a6b87e13b9dbb1aff0cb83a11814d82dc593
[analysis]: https://github.com/DopamineDriven/portfolio-2025/blob/2310a6b87e13b9dbb1aff0cb83a11814d82dc593/apps/chess-v2/src/contexts/stockfish-analysis-context.tsx
[game]: https://github.com/DopamineDriven/portfolio-2025/blob/2310a6b87e13b9dbb1aff0cb83a11814d82dc593/apps/chess-v2/src/hooks/use-game-state.ts
[engine]: https://github.com/DopamineDriven/portfolio-2025/blob/2310a6b87e13b9dbb1aff0cb83a11814d82dc593/apps/chess-v2/src/utils/engine.ts
[copy]: https://github.com/DopamineDriven/portfolio-2025/blob/2310a6b87e13b9dbb1aff0cb83a11814d82dc593/apps/chess-v2/src/scripts/mimedown-worker.ts
[fide]: https://handbook.fide.com/chapter/E012023
[cargo]: ../../Cargo.toml
[yarn]: ../../package.json
[core]: ../../crates/chessdown/Cargo.toml
[binding]: ../../crates/chessdown-node/Cargo.toml
[node-pkg]: ../../crates/chessdown-node/package.json
[version]: ../../version.sh
[rayon]: https://github.com/DopamineDriven/assetdown/blob/main/crates/audiodown/src/waveform.rs
[mime-binding]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/src/lib.rs
[worker]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/wasm/src/worker.ts
[protocol]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/wasm/src/protocol.ts
[wasm-exports]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/wasm/package.json
[wasm-build]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/wasm/tsdown.config.ts
[workflow]: https://github.com/DopamineDriven/assetdown/blob/main/.github/workflows/mimedown-node.yml
[matrix]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/ci/matrix.ts
[perft]: https://github.com/official-stockfish/Stockfish/blob/master/tests/perft.sh
[wasm-ci]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/ci/wasm/action.yml
[publish]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/ci/publish/action.yml
[publish-wasm]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/ci/publish-wasm/action.yml
