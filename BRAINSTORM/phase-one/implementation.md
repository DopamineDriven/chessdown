# ChessDown · Phase one implementation

Status (2026-12-19): **units 1 to 8 of section 10 are built**: squares,
pieces, positions, the 960 starts, FEN, legal moves, castling, perft, SAN,
the game record and PGN, in `crates/chessdown`. The fixtures every runtime
replays are in `crates/chessdown-node/__test__/fixtures`. The napi-rs
binding is in `crates/chessdown-node`, tested as a native addon and as its
WASI fallback. The WebAssembly package is in `crates/chessdown-node/wasm`,
with both builds tested in Node and its worker tested on a page in Chrome.
The workflow and its actions are in `.github/workflows` and
`crates/chessdown-node/ci`, and have run nowhere but here, step by step.
The "as built" notes under section 10 say what exists and where it departs
from this plan. Unit 9, the app, is set aside: on 2026-12-19 you chose to
publish the packages first and use them elsewhere, and not necessarily in
`chess-v2`. Sections 2 and 8, which are about that app, stand as what was
read and no longer as what comes next. These are thoughts on how to build what [the overview][overview]
describes. Section 1 lists the choices, and every one of yours
is answered.
Section 12 lists what I assumed and did not check.

What I read first: the scaffold in this repository, `mimedown` and
`mimedown-node` in AssetDown (binding, worker, tests and workflow), AudioDown's
Rayon use, every file in `apps/chess-v2` that imports `chess.js`,
`cozy-chess` 0.3.4 in the Cargo registry, `chessground` 9.2.1 in the
portfolio's `node_modules`, and the published source of `chess-startpos-rs`
0.1.1.

## 1. Decisions

"Yours" means I have a recommendation and the answer changes what gets built.
The rest are my calls. Say so if any is wrong.

| # | Question | Recommendation | Why |
| --- | --- | --- | --- |
| 1 | How many crates | The two that exist. `chessdown` stays one crate with modules | The pieces share one position type. MimeDown made the same call |
| 2 | How a move is applied | Copy-make. `Position` is a small `Copy` value and `play` returns a new one | No unmake code to get wrong. Undo restores castling rights because the earlier position is still there |
| 3 | How legal moves are found | Generate pseudo-legal moves, apply each, keep those that leave the king safe | Pins and the en passant rank trick need no special code. It hides behind `Position::legal_moves`, so a faster generator can replace it |
| 4 | Sliding attacks | Rays computed from occupancy, with no magic tables | One move list per ply is all a game needs. Criterion decides whether tables are worth adding |
| 5 | Undo and review | Two things. `undo` and `redo` change the live line. `inspect(ply)` reads any earlier position and changes nothing | The app's `undo` today only reviews ([`goToMove`][game]). The overview asks for both |
| 6 | **Decided (2026-12-18).** When a draw ends the game | FIDE's automatic rules: fivefold repetition and seventy-five moves. Threefold and fifty moves end nothing | Your call. It changes what the app does today, where `chess.js` stops at three and fifty (section 2). The view reports the repetition count and the halfmove clock, so the app can still offer a claim |
| 7 | En passant square | Kept only when a legal capture exists | Then FEN text, repetition and the rules agree on what "the same position" means (section 4) |
| 8 | Castling field | Read Shredder-FEN, X-FEN and `KQkq`. Write Shredder-FEN | chess.com writes one Chess960 start as `HBhb` in the PGN and as `KQkq` in its API (section 9). Stockfish reads all three |
| 9 | How a castle is written as a move | King's square, then the rook's square. In UCI, as input and as a legal destination | It's Chess960 UCI, it's never ambiguous, and chessground already plays it (section 3) |
| 10 | An illegal move at the JS boundary | A returned value: `{ type: "rejected", reason }`. Throw only for a caller's mistake, such as ID 1200 | CLAUDE.md asks for discriminated returns for expected failures |
| 11 | Game ID and revision | The Rust game counts revisions. The client that creates a game gives it an ID | A revision belongs to the record. An ID addresses a session, and the core has no clock or randomness to mint one |
| 12 | What a call returns | `GameSnapshot` for the live game, `PositionView` for `inspect` | Two shapes for two questions, and no null fields |
| 13 | Squares in TypeScript | A union of the 64 names, generated from a Rust string enum | `mimedown-node`'s `Mime` union is the precedent. It fits chessground's `Key` with no assertion |
| 14 | **Decided (2026-12-18).** PGN | Export, and a small importer: tags and the main line. It skips comments, NAGs and side lines and keeps none of them | Export is the overview's "survives export". The reader exists so real games can be fixtures. Yours stay out of the repository (section 9) |
| 15 | Engine lines | One stateless verb, `line(fen, moves)`, that turns UCI moves into described moves | The app needs SAN and squares for hints and continuations without touching the game |
| 16 | Worker messages | Commands written by hand. Argument and answer types derived from the generated declarations | A game is a class, so MimeDown's `Async` twin trick doesn't apply. The types still can't drift |
| 17 | Cross-runtime fixtures | Plain text written by a Rust test, replayed by Node, WASI, WASM and the browser | No JSON crate in Rust, and a reviewable diff |
| 18 | **Decided (2026-12-18).** crates.io | npm only, as your other YARGO workspaces are | The name `chessdown` is unregistered on crates.io and you hold a token, so publishing the crate later stays open. Nothing in phase one depends on it |
| 19 | **Done (2026-12-18).** `bitflags`, `serde`, `rayon` | `bitflags` is out of both manifests. `serde` and `parallel` stay as they were: features that the binding leaves off | Section 6 |
| 20 | **Decided (2026-12-18).** `chess-startpos-rs`, which you pointed at | Out, as a dependency and as a dev-dependency | Its Chess960 numbering is the same thirty lines section 4 describes. Section 6 has what I read |

## 2. What `chess.js` does in the app today

Every use I found, and what takes its place. The right column is the list of
things the binding has to offer.

| Today | Where | With ChessDown |
| --- | --- | --- |
| A new `Chess()` replays the whole history on every move, to keep repetition counts | [`makeMove`][game] | The game holds its record. `play` is one call |
| `goToMove` replays from the start. `undo`, `redo`, `goBackward` and `goForward` all call it | [`use-game-state.ts`][game] | `inspect(ply)` |
| `fen()`, `turn()`, `isCheck()`, `moves({ verbose })` grouped into destinations | [`chessboard`][board] | `PositionView`: FEN, turn, check, legal moves |
| A promotion is guessed from piece and rank before the move is made | [`handleMove`][board] | Legal moves carry their promotions |
| `captured`, `isKingsideCastle()`, `promotion` pick a sound and count captures | [`makeMove`][game] | Each played move says what it was |
| `new Chess(fen).move(uci)` reads the engine's best move | [`engine.ts`][engine] | The engine hands back the UCI string. `play` takes it |
| A PV becomes SAN by replaying it on `new Chess(move.after)` | [`evaluateSearch`][score] | `line(fen, moves)` |
| `hintSquares` walks a rank, file or diagonal between two squares | [`stockfish-analysis.ts`][score] | A castle names its king and rook squares |
| `terminalEvaluation` asks `isCheckmate()` and `turn()` | [`stockfish-analysis.ts`][score] | The snapshot's status |
| `DEFAULT_POSITION`, then `move.after` for each ply | [analysis context][analysis] | The record's start FEN, then each ply's FEN |
| `isGameOver()`, `isDraw()`, `isStalemate()` and friends | `control-panel` | One status union |
| `getComments()` | [`use-game-state.ts`][game] | Nothing. Phase one keeps no PGN comments |

Three things the app can do once the record is in Rust. They belong to the
app, and the library only has to make them possible.

- Send `position fen <start> moves <uci…>` in place of a bare FEN. Stockfish
  then sees repetitions. Today it sees one position at a time. Row 6 makes
  this matter more: a third repetition no longer ends the game, so an engine
  that can't see the history may shuffle on to the fifth.
- Key analysis by the viewed position's FEN, as it does now, and guard only
  the opponent's reply with the game ID and revision.
- Offer the king's landing square as a second way to castle where no ordinary
  king move goes there. Each castle reports `kingTo`.

## 3. The castle, checked against the board

The overview's first test needs the board to accept king-onto-rook. It does.
`tryAutoCastle` in chessground 9.2.1 takes a king moved onto its own rook on
the back rank, then puts the king on the g- or c-file and the rook on the f-
or d-file. For `g1h1` it leaves the king on g1 and puts the rook on f1.
Selecting the king and then the rook tries the move before it reselects. So
the library lists the rook's square as the castle's destination, and the app
keeps `autoCastle: true`.

Four shapes of castle, with the right the FEN grants:

| Shape | Before | Move | After |
| --- | --- | --- | --- |
| Rook only | `4k3/8/8/8/8/8/8/6KR w H - 0 1` | `g1h1` `O-O` | `4k3/8/8/8/8/8/8/5RK1 b - - 1 1` |
| King only | `4k3/8/8/8/8/8/8/3RK3 w D - 0 1` | `e1d1` `O-O-O` | `4k3/8/8/8/8/8/8/2KR4 b - - 1 1` |
| Swap | `4k3/8/8/8/8/8/8/5KR1 w G - 0 1` | `f1g1` `O-O` | `4k3/8/8/8/8/8/8/5RK1 b - - 1 1` |
| Both | `4k3/8/8/8/8/8/8/4K2R w H - 0 1` | `e1h1` `O-O` | `4k3/8/8/8/8/8/8/5RK1 b - - 1 1` |

All four were run through the app's Stockfish 19 with `UCI_Chess960` on
(2026-12-18). Each gave the position in the last column.

### What your games showed

Your games are not in this file. The ten you pasted and the 3,846 Chess960
games pulled from chess.com on 2026-12-18 sit in
`crates/chessdown-node/__test__/fixtures/private/`, which git ignores. What follows
is what the ten taught: single positions and moves, with no names, each run
through the app's Stockfish 19 with `UCI_Chess960` on. They are the cases
the committed tests should carry.

I turned all ten games into UCI by hand, and Stockfish replayed each one to
its end. Eight ends matched the FEN you sent. For the other two I worked the
FEN out and Stockfish printed the same. Seven ended in mate.

**Five castle shapes on real boards.** Three of them are missing from the
table above.

| Shape | Move | Seen as |
| --- | --- | --- |
| Rook only | `g1h1`, and `g8h8` | The overview's castle, played by both sides in one game from the start `RNQBBNKR` |
| King steps one, rook takes its square | `f1h1`, `f8h8`, and `d8b8` going long | `1r1kr1bb/1ppp3p/q3n1p1/p3Pp2/P4P2/2PNN1P1/4PB1P/QR1KR2B b EBeb - 2 10`. `d8b8` turns the top rank into `2krr1bb` |
| King crosses the rook | `d1e1` | The next move of the same game. `QR1KR2B` becomes `QR3RKB`: the king goes three squares and the rook one |
| King lands on the rook's square | `e8c8` | `q1r1k1br/pp1pp2p/4n1pQ/2p1b3/2P5/1P4P1/P2PPP1P/2RNKNBR b HChc - 0 6`. The top rank becomes `q1kr2br`. It reads like long castling in ordinary chess, though the rook starts on c8 |
| King only | `e8f8` | `qr2kr1n/p1bpp1pp/1p3p2/2p2P2/4N1P1/1P1P1P1P/P1P5/QRBBK3 b Bfb - 2 11`. The top rank becomes `qr3rkn`: the rook stays and the king goes over it |

In the second shape the rook lands on the square the king leaves, so step 2
of the rule below has to leave the king out of "empty". Read as ordinary
chess, `d1e1` and `e8f8` are a king stepping onto its own rook.

**Castling rights.** Each field is as Stockfish wrote it.

| What happened | Field | Position after |
| --- | --- | --- |
| A rook moves off its square, `Rxf3` | `FBfb` to `Bfb` | `qr1bkrnn/p1pppppp/1p6/8/5PP1/5R2/PPPPP2P/QRBBK2N b Bfb - 0 4` |
| A rook is taken at home before its side castles, `Bxa8` | `HAha` to `HAh` | `Bb1qnk1r/p3p1pp/1n1p1p2/1p6/2PP1P2/1P6/P3P1PP/R1NQNKBR b HAh - 0 9` |
| A rook is taken at home with check, `Qxh1+` | `HC` to `C` | `2k1r3/p2p3p/1p4p1/2p5/2P5/1P2B1P1/P2P3P/2R1K2q w C - 0 19` |
| One capture costs both sides, `Rxb1+` from b8 | `FBfb` to `Ff` | `4kr1q/p2ppppp/5n2/6P1/2pN4/2P1PQ2/P4PP1/Br2KRN1 w Ff - 0 13` |
| A rook leaves home and comes back, `Rb2` then `Rb1` | `GBgb` to `Ggb`, and still `Ggb` | `1rkb2r1/p1pppp2/4b3/1pP4p/q6P/3PP1P1/2PB4/1RKB2R1 b Ggb - 2 19` |
| A king is checked and nothing moves | `GBgb` stays | `1rqb1krn/pp2pppp/1n1p4/1bpP4/4P3/7P/PPP2PP1/NRQBBKRN w GBgb - 1 5` |

The fifth row is the trap. Code that works rights out from where the pieces
stand would hand `B` back. Two of the games also end with a mated king still
holding a right.

**En passant.**

- **On, and not used.** `n5k1/6p1/3p2P1/1p1Pp1pQ/2P5/8/P5P1/R1N2K2 w - e6 0
  27`. The pawn on d5 can take.
- **A capture that mates.** In
  `brkbn1rn/pppppp1p/7q/8/3PP1p1/6N1/PPP2PPP/BRKBNQR1 w GBgb - 2 4` White is
  in check and has exactly one legal move, `f2f4`. That turns en passant on:
  the field reads `f3`. Then `g4f3` gives
  `brkbn1rn/pppppp1p/7q/8/3PP3/5pN1/PPP3PP/BRKBNQR1 w GBgb - 0 5`, which is
  mate. The checker is the queen on h6, not the pawn that moved: taking the
  pawn off f4 opens her line to c1. A check test that looks only at the
  piece that moved misses it. So does a capture that forgets to lift the
  pawn from f4.

**SAN that needs a second look.**

| Move | Position before | Why |
| --- | --- | --- |
| `N1c3` | `q1kr3r/p2ppb1p/1p1bn1pQ/2pN4/2P5/1P3PP1/P2PP2P/2RNK1BR w HC - 0 10` | Knights on d1 and d5 both reach c3. A file letter can't tell them apart |
| `Nec7` | `nb1qnrk1/p3p1pp/3p1p2/3P4/2P2P2/5N2/P3P1PP/R1NQ1KBR b HA - 0 12` | Knights on a8 and e8 both reach c7 |
| `Rbd1` | `2kr2bb/1pp4p/q7/p3pp2/P4P2/2P1N3/4P1BP/QR3RK1 w - - 0 17` | Rooks on b1 and f1 both reach d1 |

**A result the board does not decide.**
`Q1k1rqbb/1rp1p2p/2Np2p1/8/3PpP2/4P1P1/PPP4P/R2KR1B1 b EA - 4 14` is check
with two legal replies, `b7b8` and `c8d7`, and the game was recorded `1-0`.
Another ends with 24 legal moves and `0-1`. ChessDown's status is ongoing in
both, so the reader keeps the `Result` tag as given.

**NAGs.** Nine of the ten, as the app wrote them, carry NAGs such as
`4. f4 $2 Bc4 $9`. The reader has to skip them.

### What the pulled archive holds

Counts only. 3,846 Chess960 games from February 2025 to December 2026, in
twelve monthly PGN files. The same months held 1,305 ordinary games, which I
did not keep.

| | Games |
| --- | --- |
| Starts covered | 948 of the 960 |
| Checkmate | 924 |
| Resignation, time or abandoned | 2,626 |
| Drawn by repetition | 45 |
| Drawn by stalemate | 7 |
| Other draws | 7 |
| Aborted, with `Result "*"` and no `Termination` tag | 237 |
| With a promotion | 144, two of them an underpromotion |
| White castles long | 813 |
| White castles from a king on b1 or c1 | 405, of which 302 long |
| 100 plies or more | 74, the longest 222 |
| Ending with a castling right still held | 1,361 |

Everything the ten lacked is in there: promotions, draws, White castling
long, castles from a king on b1 or c1, and long games.

Three things the archive says about the reader:

- **`Termination` can be missing.** The 237 aborted games have moves and a
  `CurrentPosition`, a `Result` of `*`, and no `Termination`.
- **Two castling notations in one file.** Every start `FEN` tag uses
  Shredder letters. `CurrentPosition` uses `KQkq` letters, and in five games
  a file letter beside them, such as `KBb` and `DQ`. The reader has to take
  a field that mixes both.
- **No NAGs and no side lines** in any of the 3,846 as the API writes them.

### The rule

As code has to state it:

1. The right exists: the game still records a rook file for that side.
2. Take the squares the king crosses and lands on, and the squares the rook
   crosses and lands on. All are empty, not counting the king and that rook.
3. The king is not in check, and no square it crosses or lands on is attacked.
   **Attacks are computed with the king and the castling rook lifted off the
   board.** Section 12 has the argument that this equals the two-step rule.
4. The king lands on the g- or c-file and the rook on the f- or d-file.

The lifted rook is the case that standard chess never meets:

```text
4k3/8/8/8/8/8/8/qRK5 w B - 0 1
```

White's rook on b1 shields the king from the queen on a1. Castling long would
leave the king on c1 and move the rook to d1, into check. `c1b1` must be
missing from the legal moves. Stockfish 19 agrees: it lists four moves here,
`b1a1`, `c1d2`, `c1c2` and `c1d1`, and no castle.

A right is lost when the king moves, when its rook leaves its square, and
when its rook is captured on its square. A second rook on the back rank never
holds a right, so moving it changes nothing.

## 4. The core crate

### Layout

One module per idea, tests beside each as `name/tests.rs`, as MimeDown does.

```text
crates/chessdown/src/
├─ lib.rs        the facade: what the crate exports
├─ square.rs     Square, File, Rank
├─ piece.rs      Color, Role, Piece
├─ bitboard.rs   Bitboard(u64)
├─ attacks.rs    what a piece on a square attacks, given what is occupied
├─ position.rs   placement, turn, castling, en passant, the two counters
├─ castling.rs   the rook file for each right, and the rule in section 3
├─ moves.rs      Move, the move list, legal_moves, play
├─ start.rs      Scharnagl ID to position and back
├─ fen.rs        read and write
├─ uci.rs        a move as text for the engine
├─ san.rs        a move as text for a person
├─ pgn.rs        a game as text
├─ game.rs       the record: play, undo, redo, inspect, status
├─ perft.rs      counting move sequences
└─ error.rs
```

### Types

```rust
pub struct ScharnaglId(u16); // 0..=959, made with TryFrom<u16>

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Position { /* 8 bitboards, turn, castling, en passant, counters */ }

impl Position {
  pub fn legal_moves(&self) -> MoveList;
  pub fn play(&self, mv: Move) -> Result<Position, IllegalMove>;
  pub fn same_position(&self, other: &Position) -> bool;
}

pub enum Start {
  Chess960(ScharnaglId),
  Custom(Position),
}

pub struct Game { /* start, one Position per ply, the moves, the live length, the revision */ }

impl Game {
  pub fn new(start: Start) -> Game;
  pub fn play(&mut self, mv: Move) -> Result<&Played, IllegalMove>;
  pub fn undo(&mut self) -> bool;
  pub fn redo(&mut self) -> bool;
  pub fn inspect(&self, ply: usize) -> Option<View<'_>>;
  pub fn status(&self) -> Status;
  pub fn revision(&self) -> u32;
}
```

`Position` is a value and `play` on it is pure. `Game` is the one thing that
changes, and it has one owner. `Start::Custom` exists because the first test
is not one of the 960 starts. Double Fischer Random is out.

`MoveList` wraps an `ArrayVec<Move, 256>` and keeps `arrayvec` out of the
public API. FEN validation caps each side at 16 pieces so that the bound
holds for a position that came from text.

### What "the same position" means

FIDE counts two positions as the same when the same side is to move, the same
pieces stand on the same squares, and the same moves are possible, castling
and en passant included. That is four of FEN's six fields, on one condition:
the en passant square is recorded only when a capture there is legal.
Otherwise a double push that nobody can answer makes a position look new.

So `play` checks the capture before it records the square. Then FEN text,
`same_position` and the repetition count can't disagree, and the three
runtimes compare FEN strings and learn everything. `cozy-chess` records the
file after every double push, so comparisons with it go field by field.
Stockfish 19 follows the same rule in the six cases I ran. After `1. e4`
from the start it writes `-`, and with a black pawn on d4 it writes `e3`. It
drops the square when the pawn that could take is pinned along the rank or
down the file, and when the king is in check and taking does not end it. It
keeps the square when taking removes the pawn that gives check.

Repetition compares positions directly, looking back no further than the
halfmove clock allows. The clock stops at 150 and only every second position
has the same side to move, so that is at most 75 small comparisons per move. I
would leave Zobrist keys out of phase one. They add a table of constants and
an incremental update to keep right, and nothing here needs a hash.

### Starts

The Scharnagl number decodes in four steps: `n % 4` places the light-squared
bishop on b, d, f or h. The next `% 4` places the dark-squared bishop on a,
c, e or g. The next `% 6` places the queen on the nth free square. What is
left, 0 to 9, picks the knights' two squares out of five. Rook, king, rook
fill the rest. 518 gives bishop f, bishop c, queen d, knights b and g. I
checked that by hand.

The inverse, position to ID, is worth having. PGN import uses it to store the
ID with the game, and the app can show the number of a game it loaded.

### Notation

- **FEN.** Section 1, rows 7 and 8. Reading validates what move generation
  relies on: one king a side, the side that just moved not in check, a rook
  on every file the castling field names, no pawn on a back rank.
- **UCI.** Read by matching the text against the position's legal moves.
  Nothing parses squares and then hopes the move is legal.
- **SAN.** Disambiguate among legal moves, so a pinned twin does not force a
  file letter. `O-O` and `O-O-O` in every shape. `+` and `#` need the move
  applied, which copy-make makes cheap.
- **PGN, written.** The seven standard tags, then `[Variant "Chess960"]`,
  `[SetUp "1"]` and `[FEN "…"]`. The caller passes names and the date, and
  the result when the game ended away from the board. The core reads no
  clock.
- **PGN, read.** Tags and the main line. Comments, NAGs and side lines are
  skipped. A game with no `FEN` tag starts from 518. Each move is matched
  against the legal moves by its SAN, with `+`, `#` and annotation marks set
  aside. A move that matches nothing is an error that names the ply. The
  `Result` tag is kept as the file gives it, because a resignation leaves
  the board undecided (section 3). A missing `Termination` tag is not an
  error.

### The record

`Game` keeps a `Position` for every ply. At about 100 bytes each, a long game
is a few kilobytes. `undo` and `redo` move the live length. `play` after an
`undo` drops what was undone. `inspect(ply)` reads any position up to the
live one.

The revision goes up by one on every `play`, `undo` and `redo` that changes
something. A rejected move leaves it alone. Ply can't do this job: undo and
then a different move gives the same ply and a different position.

`undo` takes back one ply. Against an engine the app calls it twice.

### Status

```rust
pub enum Status {
  Ongoing,
  Checkmate { winner: Color },
  Draw(DrawReason),
}

pub enum DrawReason {
  Stalemate,
  InsufficientMaterial,
  FivefoldRepetition,
  SeventyFiveMoves,
}
```

The game ends by itself on checkmate, stalemate, insufficient material, the
fifth occurrence of a position, or 75 moves by each side with no capture and
no pawn move. Checkmate wins over a clock that runs out on the same move.
Insufficient material is the usual list: bare kings, one minor piece, or
bishops all on one colour.

Threefold repetition and fifty moves end nothing. Every view carries the
repetition count and the halfmove clock, so an app can offer the claim.
Resignation, time and a claimed draw are the app's to record.

### Errors

`thiserror` enums, one per thing that can be wrong: `FenError`,
`IllegalMove`, `SanError`, `PgnError`, and an out-of-range ID. No strings
inside the core, and no panics on input.

## 5. The binding

`chessdown-node` stays thin: conversions and error mapping, as in
[MimeDown's binding][mime-binding].

- A class, `ChessDown`, wrapping one `Game`. Factories `start(id)` and
  `fromFen(fen)`. Methods `play`, `undo`, `redo`, `snapshot`, `inspect`,
  `pgn`.
- Free functions for what needs no game: `startFen(id)`, `scharnaglOf(fen)`,
  `line(fen, moves)`, `perft(fen, depth)`.
- Everything is synchronous. A move takes microseconds. Only `perft` gets an
  `Async` twin on an `AsyncTask`, since a deep count can block.
- Numbers from JS arrive as `f64` and are checked to be whole and in range,
  the way MimeDown's `whole()` does it. A `u32` parameter would quietly cut
  518.7 down.
- Squares, colours and roles are Rust string enums. Status and move kind are
  structured enums, which reach TypeScript as unions keyed on `type`.
- Output types are `#[napi(object, object_from_js = false)]`.

What the declarations should come out as, roughly:

```ts
type Play =
  | { type: "played"; snapshot: GameSnapshot }
  | { type: "rejected"; reason: "malformed" | "illegal" | "gameOver" };

interface GameSnapshot {
  revision: number;
  startId?: number;        // absent for a start that is none of the 960
  startFen: string;
  moves: Played[];         // the live line
  canUndo: boolean;
  canRedo: boolean;
  live: PositionView;
  status: Status;
}

interface PositionView {
  ply: number;
  fen: string;
  turn: Color;
  check: boolean;
  legalMoves: Described[];
  lastMove?: Played;
  repetitions: number;     // how often this position has stood, this one included
  halfmoveClock: number;   // plies since a capture or a pawn move
}

interface Described {
  uci: string;             // "g1h1"
  san: string;             // "O-O"
  from: Square;
  to: Square;
  piece: Role;
  captured?: Role;
  promotion?: Role;
  kind:
    | { type: "normal" }
    | { type: "enPassant"; pawn: Square }
    | { type: "castle"; side: Side; kingTo: Square; rookFrom: Square; rookTo: Square };
}

interface Played extends Described {
  fen: string;             // the position after the move
}
```

napi-rs writes `Played` out in full. The sketch shortens it with `extends`.
The worker's client adds one more `reason`, `stale` (section 7).

`perft` is in the surface mostly for tests. One number per position proves
that a WASM build generates the same moves as the native one, which a replay
of chosen games can't.

The `.d.ts` is generated. I would not hand-edit it or reach for `ts_type`.

## 6. Dependencies

| Crate | Now | I would | Why |
| --- | --- | --- | --- |
| `thiserror` | core | Keep | Typed errors, as the family does |
| `arrayvec` | core | Keep, behind `MoveList` | Move lists without the heap, in a game and in perft |
| `bitflags` | removed 2026-12-18 | Stay out | I couldn't find its job. A bitboard is a `u64` newtype with operators, not a set of named flags. Castling rights need rook files, so four flag bits can't hold them. It is still in `Cargo.lock`, because `napi` and `proptest` use it |
| `serde` | optional | Keep the feature, add derives late | Nothing in phase one consumes it: the binding must not pass JSON, and the save format is PGN. Each derive becomes a wire format someone depends on, so squares and positions should serialize as `"e4"` and FEN, written by hand |
| `rayon` | optional | Keep, for `perft` only, off in the binding | A game is sequential. Perft split at the root is the one job that divides. Follow AudioDown: a depth threshold and identical results either way |
| `cozy-chess` | dev | Keep | Starts, legal move sets and perft to compare with. It writes a castle as king onto rook too, so move lists compare as text. It has no SAN, PGN or repetition, so those need other evidence |
| `proptest` | dev | Keep | Random games shrink to the shortest failing line |
| `criterion` | dev | Keep | Decides rows 3 and 4 of section 1 |
| `napi`, `napi-derive`, `napi-build` | binding | Keep | No Tokio: nothing here does I/O |

### `chess-startpos-rs`

What it is, from its 0.1.1 source: a generic engine for arranging pieces on a
row of squares under constraints, with a `chess` module of presets. The
presets count 1, 5040, 2880 and 960 arrangements. It is MIT, edition 2021,
MSRV 1.80, published in May 2026, with no build script and no `unsafe`. It
depends on `fastrand` always and `serde` optionally. crates.io lists no
crate that depends on it.

The part ChessDown would use is two methods on the Chess960 preset:

```rust
pub fn sp_id(&self, id: u32) -> Option<Vec<Piece>>;        // 518 gives RNBQKBNR
pub fn sp_id_of(&self, arrangement: &[Piece]) -> Option<u32>;
```

`sp_id` does not run the constraint engine. It decodes the number directly,
in the same four steps as section 4 and with the same table of knight pairs.
`Piece` is the crate's own enum of five kinds, with no pawn.

- **As a dependency of the core: no.** It would put a generic solver and
  `fastrand` into the addon and the WASM build to do thirty lines of
  arithmetic. The core would still convert its `Vec<Piece>` into a
  `Position`. And the numbering is the one thing a Chess960 library should
  hold itself.
- **As a dev-dependency: possible, and left out (your call).** It would be a
  second implementation to agree with, and unlike `cozy-chess` it has the
  inverse. Its `shuffle()` also lists all 5040 arrangements, which is a ready
  set for checking that our inverse refuses the 4080 that aren't Chess960.
  But `cozy-chess` already checks all 960 forwards, a round trip checks the
  inverse, and proptest can shuffle eight pieces. That is a new crate for
  agreement we already have.
- **Where it would earn its place.** Its real feature is drawing: narrow a
  preset with a constraint, such as the queen on d1, and sample it with a
  seed. If choosing a start ever moves from the app into Rust, so that every
  runtime draws the same start from the same seed, this is the crate to look
  at again. The overview leaves drawing to the app.

Considered and left out:

- **`shakmaty`.** It would check SAN and PGN for us, and it's GPL-3.0. Even as
  a dev-dependency I would not bring that into an MIT repository without you
  choosing to.
- **`serde_json`.** Only the fixtures would use it. Plain text avoids it.
- **`rand`, `uuid`, `getrandom`.** The core has no randomness. The client
  mints game IDs, and proptest brings its own generator.
- **A magic bitboard crate, a PGN crate.** Both are small enough to own, and
  owning them is the point of the project.
- **`wasm-bindgen`.** The family's WASM is napi-rs on WASI. One binding crate
  serves both.

## 7. The WASM package and worker

The files mirror [MimeDown's][wasm-exports]: `wasm/package.json` with the
same exports, `src/protocol.ts`, `src/client.ts`, `src/worker.ts`,
`tsdown.config.ts`, and `dist/worker.js` beside `dist/worker.wasm`.

What changes, because a game has state:

- **Messages name commands.** `start`, `play`, `undo`, `redo`, `snapshot`,
  `inspect`, `pgn`, `line`. Each message's `args` and each answer's `value`
  are `Parameters` and `ReturnType` of the generated class's method of that
  name. `ready`, `broken`, `answer` and `failed` stay as they are.
- **The worker holds one game.** `start` replaces it in place. A record is a
  few kilobytes, so there is no reason to end the worker between games.
- **The client mints the game ID** and puts it on every snapshot it hands
  out. `play` accepts an optional `{ gameId, revision }`. If either differs
  from the worker's, the answer is `rejected` with reason `stale`. That is
  the overview's last test: an opponent's reply to the old game can't land
  on the new one, and the check happens where the game lives.
- **Calls are answered in order,** so revisions reach the page in order.

What I would not copy from MimeDown until a test shows the need:

- `buffer.ts`. It stands in for `Buffer` when a build returns bytes.
  ChessDown returns strings and plain objects.
- `own()` and `OnThePage`. Both exist for `Uint8Array`.
- The twelve-case `switch` in the worker and its twin in the client. With
  eight verbs it is still fine. If it grows, the union can drive one lookup.

One alternative I weighed: load the WASM in the page and call it
synchronously, with no worker. Calls would be simpler. The worker pair wins
anyway. It is served by address, so the app's bundler never sees the WASI
runtime, and the app already has the copy step for MimeDown.

## 8. What the app keeps

For orientation only. None of it is built here.

- Draw IDs, colours and difficulty. All 960 play by the same rules.
- Two Stockfish workers with `UCI_Chess960` set to `true`.
- The board, promotion dialog, sounds, captured pieces and the chart.
- A third copy step beside the two it has, for `/workers/chessdown/`.

## 9. Tests

Each layer answers a different doubt.

| Layer | Doubt | How |
| --- | --- | --- |
| Starts | Is each of the 960 right | All IDs against `cozy-chess`. All distinct. 518 by name. ID to position to ID |
| Castling | Section 3 | The seven shapes, the lifted rook, a blocked path, a crossed attack, each way of losing a right, the rook that goes home, two rooks on one side |
| Move sets | Does generation match another implementation | Random games from all 960 starts with proptest, comparing legal moves with `cozy-chess` at every ply |
| Perft | Does it hold at depth | [Stockfish's cases][perft], plus counts from `cozy-chess` for a spread of starts. Deep ones run in release |
| SAN | Is the text right | The three positions in section 3, and hand cases for promotion, en passant and mate. For ID 518, `chess.js` in the Node tests would be a second opinion on every SAN string. It is a new dev dependency, so only if you want it |
| PGN | Does a game survive text | Export, import, compare. On a machine that has games, every one replays to its end and every move comes back out as the SAN the file has |
| Record | Do undo and redo hold | proptest over random commands: undo then redo restores the snapshot, a rejected move changes nothing, revisions only rise |
| Runtimes | Do Rust, Node and the browser agree | The fixtures below |

### Real games, kept out of the repository

No game of yours is committed, and none will be. That was your call on
2026-12-18. The games live in
`crates/chessdown-node/__test__/fixtures/private/`, where AssetDown keeps
its private fixtures, under the ignore rule the scaffold already has.
`chesscom/` holds the 3,846 pulled from the API. `app/` holds the ten you
pasted, with the UCI and final FEN I checked for each. Anyone who clones the
repository brings their own.

The Rust tests reach that folder the way AudioDown's and DocxDown's do,
from `CARGO_MANIFEST_DIR` and `../chessdown-node/__test__/fixtures/`. The
committed fixtures below go in the same `fixtures` folder, one level up from
`private`.

That splits the tests in two:

- **What CI runs** is committed and holds no game: the positions in section
  3, the scripted fixtures below, the comparison with `cozy-chess`, and
  perft.
- **What runs on a machine that has games** is one test that reads every
  PGN file in the private folder. With the folder empty it says so and
  passes.

Getting games takes chess.com's public API and no key:

```text
https://api.chess.com/pub/player/<handle>/games/archives          the months that exist
https://api.chess.com/pub/player/<handle>/games/<YYYY>/<MM>       one month, as JSON
https://api.chess.com/pub/player/<handle>/games/<YYYY>/<MM>/pgn   one month, as one PGN file
```

In the JSON each game has `pgn` and `rules`, which is `chess960` or `chess`.
That is how the Chess960 games were picked out.

What the API writes, checked on a public account's month and then on your
3,846:

| In the file | For us |
| --- | --- |
| A Chess960 game has `[Variant "Chess960"]`, `[SetUp "1"]` and `[FEN "… w HBhb - 0 1"]` | The start is in the file, in Shredder letters |
| An ordinary game has none of the three | No `FEN` tag means 518 |
| `[CurrentPosition "…"]` holds the final FEN. Its castling field uses `KQkq` letters, with a file letter now and then | Every game brings its own expected ending. Compare all of it but the halfmove clock, which chess.com restarts at every castle |
| `{[%clk 0:02:59.6]}` follows every move, and Black's moves are numbered `1...` | The reader skips both |
| Castles are `O-O` and `O-O-O` | As we write them |
| No NAGs and no side lines | The app is different: a reviewed game copied from it has NAGs |
| `[Termination "…"]`, in nine wordings, or missing | Below |

Each game then checks four things, and nobody writes an expectation:

1. Every move in the file matches exactly one legal move.
2. Our SAN for that move is the text the file has.
3. The final position equals `CurrentPosition`, the halfmove clock aside.
4. The ending agrees with `Termination`, where the board decides it.

| Ending | Of 3,846 | What the test expects |
| --- | --- | --- |
| Won by checkmate | 924 | Checkmate, with the winner `Result` names |
| Drawn by stalemate | 7 | Stalemate |
| Drawn by repetition | 45 | Ongoing, with `repetitions` at 3. chess.com stops these itself; row 6 does not |
| Drawn by insufficient material | 1 | Compared and listed. chess.com's list may be wider than ours |
| Resignation, time, abandoned, agreement, timeout vs insufficient material | 2,632 | Ongoing |
| Aborted, with no `Termination` | 237 | Ongoing |

A game copied out of the app is barer than the API's. Each of your ten has
eight tags: `White`, `Black`, `Result`, `Variant`, `WhiteElo`, `BlackElo`,
`SetUp` and `FEN`. The moves have no clock comments and no `1...`, and nine
of the ten have NAGs. There is no `CurrentPosition` and no `Termination`, so
such a game brings no expected ending unless the final FEN is copied too.
The FEN the app copies writes castling rights in Shredder letters. The
reader has to take both forms.

### One set of fixtures for every runtime

A Rust test plays a list of scripted games and writes, for each ply, the
move, its SAN, the FEN after, the sorted legal moves and the status. The file
is plain text, one ply per line, fields separated by tabs. The same test
fails when the committed file differs from what it would write, and rewrites
it when asked to.

Every other runtime replays the scripts and compares line by line: the native
addon, the forced WASI fallback, both WASM builds, and the worker on a page
under Playwright as [MimeDown does][browser]. The scripts include the seven
castles with undo and redo, a fivefold repetition, a seventy-five-move draw
started from a FEN whose clock already reads 148, a stalemate, a promotion
with check, an en passant that is pinned, the en passant mate from section
3, a stale `play`, and the first ply of all 960 starts.

## 10. Order of work

Each unit ends with something that runs.

1. **Squares, pieces, positions, starts, FEN.** Ends when all 960 starts
   match `cozy-chess` and FEN round-trips.
2. **Attacks, moves, castling, perft.** Ends when the overview's castle
   passes, with the rest of section 3, the comparison and the perft cases.
3. **UCI and SAN.**
4. **The record.** Play, undo, redo, inspect, revision, status, PGN.
5. **Fixtures.** The generator and the committed files. The one test that
   reads the private folder of real games was built with unit 4.
6. **The binding.** Class, types, native tests, the WASI fallback test.
7. **The WASM package.** Both builds, protocol, client, worker, browser test.
8. **CI and release.** The workflow, the composite actions, `version.sh`,
   then the commit `chessdown@0.1.0`.
9. **The app.** In `portfolio-2025`, after the packages exist. Set aside
   on 2026-12-19: the packages are to be published first and used
   elsewhere. What is left of phase one is the first run of the workflow on
   GitHub and the release commit, `chessdown@0.1.0`.

Units 1 to 4 need no Node at all. I would finish them before unit 6 starts,
so the binding wraps an API that has stopped moving.

### Unit 1, as built (2026-12-18)

Written test first: 46 tests, all passing, with `cargo fmt --check` and
`cargo clippy --workspace --all-features --all-targets -- -D warnings` clean.

What exists, in `crates/chessdown/src`:

| File | What it holds |
| --- | --- |
| `square.rs` | `File`, `Rank`, `Square`, read from and written as `e4` |
| `piece.rs` | `Color`, `Role`, `Piece`, with FEN's letters |
| `bitboard.rs` | A set of squares in a `u64`. Private to the crate |
| `attacks.rs` | What a knight, king, pawn, bishop and rook attack, by stepping. Private |
| `castling.rs` | `Wing` and `CastlingRights`: the rook's file for each right |
| `position.rs` | `Position`, and the checks that refuse parts that cannot be one |
| `start.rs` | `ScharnaglId`, `Position::start(id)` and `ScharnaglId::of(&position)` |
| `fen.rs` | `FromStr` and `Display` for `Position` |
| `error.rs` | `FenError`, `PositionError`, `InvalidScharnaglId`, `ParseSquareError` |
| `testing.rs` | Squares and sets written by name, for the tests |

What the tests settle:

- **All 960 starts are the ones `cozy-chess` gives**, as identical FEN text.
- **The ten start numbers worked by hand were right**: 425, 428, 591, 479,
  329, 492, 753, 817, 869 and 657.
- **28 positions Stockfish wrote read and write back unchanged**, castling
  fields and en passant squares included. They are the ones in section 3.
- **The castling field reads in all three spellings**, and in chess.com's mix
  of two (`KBb`).
- **En passant follows row 7**, in the six cases Stockfish was asked about.

Where it departs from the plan:

- **`attacks.rs` came forward from unit 2.** Reading a FEN has to refuse a
  position where the side that just moved is in check, and has to know
  whether an en passant capture is legal. Both need to know what attacks a
  square. Move generation is still unit 2.
- **A FEN must have all six fields.** Four-field text is refused. That can be
  loosened if a perft file needs it.
- **Move number 0 is refused.** A game starts at move 1.
- **A side may have at most sixteen pieces.** Nothing counts pawns or
  promoted pieces beyond that.
- **Names.** The side of the board a king castles toward is `Wing`, since
  `Side` reads as a color. A FEN is read with `parse` and written with
  `to_string`, and there is no `from_fen`. The start is `Position::start(id)`.
  The `Start` enum in section 4's sketch waits for the game record in unit 4.
- **A square is a file and a rank**, not a number. No code casts between the
  two.

Not done in unit 1, and not forgotten: `same_position` waits for the record
that counts repetitions, and nothing is exported to Node yet.

### Unit 2, as built (2026-12-18)

Written test first again: 58 tests pass in two seconds unoptimized, and two
more that count millions of positions pass in an optimized build
(`cargo test --release -- --ignored`). Formatting and Clippy are clean with
and without the features.

What was added:

| File | What it holds |
| --- | --- |
| `moves.rs` | `Move`, read from and written as `g1h1` or `a7a8q`. `MoveList`. `Position::legal_moves` and `Position::play` |
| `castling.rs` | The rule of section 3, and where a king and rook land on each wing |
| `perft.rs` | `perft(&position, depth)`, split across threads from depth 4 with the `parallel` feature |

What the tests settle:

- **Legal moves match Stockfish** in 22 small positions, each chosen for one
  rule: every way a castle is stopped, pins, checks, double check,
  promotions, and the shielded king of section 3.
- **`play` gives the position Stockfish gives** for 29 single moves. They
  include all seven castle shapes, every way of losing a right, the rook that
  goes home, both en passant cases, promotions and the two counters.
- **Perft matches Stockfish** on 13 positions: the six that engine writers
  use, three Chess960 starts and four Chess960 middle games with a king
  beside its rook. The deepest is the ordinary start five moves deep,
  4,865,609.
- **All 960 starts match `cozy-chess`** four moves deep, about 190 million
  positions.
- **256 random games match `cozy-chess`**, move list by move list and
  position by position, for up to 100 moves each.

I also broke the rules on purpose, twelve ways, to see that the tests notice.
Eleven breaks were caught, each by more than one test. The twelfth cannot be
caught, and that says something about the rule:

- **Lifting the rook is belt and braces.** Judging attacks without lifting
  the castling rook changes no result. Every move is already played on a copy
  and dropped if the king is left attacked, and that catches the shielded
  king of section 3 by itself. The rule still lifts the rook, so that it is
  right without leaning on the later check.

Where it departs from the plan:

- **A position's pieces must be ones a game could leave.** At most eight
  pawns a side, and no more queens, rooks, bishops and knights than the
  missing pawns could have become. It replaces the sixteen-piece limit of
  unit 1, which fifteen queens would have passed. This is what keeps a
  position's legal moves within the 256 a `MoveList` holds.
- **`Move` reads its own text** with `parse`, in unit 2 and not unit 3. That
  only checks the text is a move. `Position::play` is what says whether it
  is legal.
- **Perft does not need tables.** The stepping attacks of unit 1 count about
  40 million positions a second on one thread. Row 4 stands, and Criterion
  has nothing to decide yet.
- **Internally a move is found by a callback**, with no list of candidates.
  `legal_moves`, `play` and `perft` all run on the same pass, which hands
  over each legal move with the position it gives.

### Unit 3, as built (2026-12-18)

Written test first: 73 tests pass in about two seconds, with the two deep
ones still passing in an optimized build. Formatting and Clippy are clean.

What was added:

| File | What it holds |
| --- | --- |
| `san.rs` | `Position::san(mv)` writes a move as `Nf3`, `exd5`, `O-O` or `a8=Q+`. `Position::parse_san(text)` reads one |
| `moves.rs` | `Position::is_check()`. Each legal move now carries the piece that moves, what it takes and what kind of move it is |

What the tests settle:

- **Every legal move is written as `chess.js` writes it** in 14 positions of
  ordinary chess, 393 moves. Eight of the positions were set up to ask for
  one thing each: a rank digit, a whole square, a pinned twin that asks for
  nothing, mate, taking in passing, promotion.
- **31 Chess960 moves are written as chess.com wrote them**: castles of every
  shape, `N1c3`, `Nec7`, `Rbd1`, checks, the discovered check, and mates
  including the en passant one.
- **Whatever is written reads back as its move**, in those tables and in
  every position of 96 random games.
- **Reading is forgiving, and still refuses what it must.** A move written
  more fully than it needs, without its capture mark, with zeros for a
  castle, without `=` in a promotion, or with `!?` after it is read. Text
  that fits two moves, fits none, or is no notation is refused, each with
  its own error.

Then a run that is not a test, because the games are private. I replayed all
3,846 pulled games through the reader and the writer with a harness I have
since deleted:

- **179,454 moves, none unread.** Every move chess.com wrote was read as one
  legal move.
- **None written differently.** Our notation for each of those moves is
  chess.com's, letter for letter.
- **Every game ends on the position in its `CurrentPosition` tag, except for
  one number in 78 of them.** The halfmove clock differs, and only that.

The 78 turned out to be chess.com's doing. It restarts its halfmove clock at
every Chess960 castle. That one rule reproduces its clock in all 3,846 games,
and seven narrower guesses did not. Stockfish does not restart it, nor does
FIDE, and section 3's positions have our count matching Stockfish's. So the
real-games test compares everything in `CurrentPosition` but the clock.

I broke the notation rules on purpose twelve ways. Eleven were caught. The
twelfth showed a gap: nothing tested that a bare square such as `d5` means a
pawn moving along its own file, and never a capture. There is a test now.

Where it departs from the plan:

- **Reading does not compare text.** The plan was to match a move against
  the notation of each legal move. It reads what the text says instead (the
  piece, the file and rank it leaves, the square, what a pawn becomes) and
  takes the one legal move that fits. That is what lets a move written more
  fully than it needs be read.
- **There is no `uci.rs`.** An engine's move is `Move`'s own text, read with
  `parse` and written with `to_string`, and `Position::play` decides whether
  it is legal. Unit 2 built that.

### Unit 4, as built (2026-12-18)

Written test first: 132 tests pass in about two and a half seconds. Three
more want an optimized build and pass in about the same time, the replay of
your games among them. Formatting and Clippy are clean. With this unit the
core crate holds everything phase one asks of it.

What was added:

| File | What it holds |
| --- | --- |
| `game.rs` | `Game`: `new(start)`, `play`, `undo`, `redo`, `inspect(ply)`, `live()`, `status()`, `revision()`, and `moves()`, `position()`, `ply()`, `can_undo()`, `can_redo()`, `start()`, `start_id()`. With it `Status`, `DrawReason` and `View` |
| `described.rs` | `Described`: a legal move with its notation, the piece that moves, what it takes, its `MoveKind` and the position after it. `Position::describe(mv)` gives one and `Position::described_moves()` gives all |
| `pgn.rs` | `Game::pgn(tags)` writes a game. `PgnReader::new(text)` reads the games of a file one after another, each as a `PgnGame` (its tags and a `Game`) or a `PgnError` |
| `position.rs` | `Position::same_position(&other)` and `Position::is_insufficient_material()` |
| `error.rs` | `PlayError`, which is `Illegal(Move)` or `GameOver`, and `PgnError`, which names the line and, for a move, its number in the game |

What the tests settle:

- **The record follows what is done to it.** A property test plays, misplays,
  takes back and puts back at random from any of the 960 starts, 128 runs of
  up to 80 commands. After every command the game stands where the same
  moves made one at a time on a bare position leave it. The revision goes up
  by exactly one for each command that changes something, and a command that
  changes nothing leaves the whole game equal to what it was.
- **Taking a castle back gives the right back**, in the four shapes of
  section 3. A rook that walks home does not bring its right back, and
  taking those moves back does.
- **The endings agree with outside answers.** Stockfish 19 for three
  stalemates, a mate on the 150th ply and the clocks. `chess.js` for
  nineteen positions that do or do not have the pieces to mate.
- **A position is counted as come again when `chess.js` counts it**, in four
  scripted games: a plain shuffle, one where the rooks first walk out and
  home and so cost a right each, one where the pawn that has just moved two
  can be taken in passing, and one where it cannot.
- **The fifth time ends the game and the fourth does not.** The count reads
  1, 2, 3, 4, 5 at plies 0, 4, 8, 12 and 16 of the shuffle.
- **Seventy-five moves.** From a clock of 148, one quiet ply leaves the game
  going and the next ends it. A pawn move starts the count again. A mate on
  the ply that fills the count is a mate.
- **`play` refuses once the game has ended**, which was your call, and the
  game is then as it was. The move that ended a game can be taken back, the
  game goes on from there, and it can be put back.
- **A game is written as the PGN standard lays one out**: the exact text of
  a short game, the three results the board can decide, a start with Black
  to move, quotes and backslashes in a tag, and lines that stop short of the
  eightieth column.
- **A game is read in both of chess.com's dialects**, from files I wrote by
  hand: clocks after every move and `1...` numbering, and the app's bare
  tags with NAGs. Comments in braces and to the end of a line, side lines
  inside side lines, and move numbers joined to their moves are passed over.
- **One bad game does not stop a file.** Each of a move that cannot be read,
  an illegal move, a move after the end, a `FEN` tag that holds no position,
  a tag that is not written as one and a comment left open is refused with
  its line, and the next game is still read.
- **Whatever is written reads back as the same game**, in 64 random games,
  and writing it again gives the same text.

Then your games, which are a test now and still not in the repository.
`pgn/private_tests.rs` reads whatever is in the private folder, prints counts
and never a name or a move, and passes saying so when the folder is empty.
On this machine:

- **3,846 games and 179,454 moves, all read.** Every move is written as
  chess.com wrote it, and every game ends on its `CurrentPosition`, the
  halfmove clock aside.
- **Every ending agrees.**

  | chess.com says | Games | On our board |
  | --- | --- | --- |
  | Won by checkmate | 924 | Checkmate, for the side `Result` names: White 495, Black 429 |
  | Drawn by stalemate | 7 | Stalemate |
  | Drawn by repetition | 45 | Ongoing, with the position standing for exactly the third time |
  | Drawn by insufficient material | 1 | Drawn, for the same reason |
  | Drawn by timeout vs insufficient material | 5 | Ongoing |
  | Resignation, time, abandoned, agreement | 2,627 | Ongoing |
  | Aborted, with no `Termination` | 237 | Ongoing |

- **chess.com stops a game at the third repetition.** All 45 say so, which
  settles what section 12 had from memory.
- **The ten games from the app** start from the numbers, run to the lengths
  and end on the positions noted for them, move for move.

The 3,846 take 53 seconds unoptimized and about two optimized, so that test
runs with the deep ones: `cargo test --release -- --ignored`. The ten run
every time.

I broke the new code on purpose, fifty ways at first. The tests as first
written caught 43. Six showed a gap, and each has a test now:

- a line of moves that would end in exactly the eightieth column;
- a `;` comment inside a side line that closes a bracket;
- the tag that ends one game being kept as the next game's first;
- a refused game ending at its own result when the next game has no tags;
- which of two `FEN` tags a game starts from, which is the first. I saw
  that nothing tested it and wrote the test before running the break;
- what counts as a move number. That one changed the rule as well as the
  tests, as the last list says, and the change opened a seventh gap: that
  the digits of a mark such as `$2` belong to the mark.

The one break left did not fail a test. It hung the run: with the rule for
`;` comments taken out, the reader stood still on the semicolon for ever.
Nothing a file holds can do that to the code as it is. But it showed that
reading a word moved on only because two lists of characters agreed, so
`word` now always takes at least one character. Run again at the end, 51 of
52 breaks are caught. The one left takes that guard out, and no file can
reach it.

Where it departs from the plan:

- **`Game::new` takes a position, and there is no `Start` enum.** The number
  of the start is worked out from the position by `start_id()`. So a game
  read from a PGN knows its number, and a start has one way of being said
  and not two. The binding's `startId` is then absent only when the start is
  none of the 960.
- **One type for a move told in full, not two.** `Described` carries the
  position after the move, so the sketch's `Played` is the same thing. Its
  `MoveKind` is `Normal`, `EnPassant { pawn }` or `Castle { wing, king_to,
  rook_from, rook_to }`.
- **`View` is plain data**: the ply, the position, the move that gave it and
  how often it has stood. The status is the game's and not a view's, since
  no position before the last can be one the game ended on.
- **When two reasons for a draw hold at once** the one given is the first of
  stalemate, insufficient material, fivefold repetition, seventy-five moves.
  The rules do not say, and a mate comes before all of them.
- **The result in a PGN is the caller's when it is one of the four**, and
  the board's otherwise. `Variant`, `SetUp` and `FEN` are always the game's
  own, whatever tags are passed.
- **The reader is an iterator.** It hands back one game or one refusal at a
  time and goes on after a refusal.
- **A game that goes on after it has ended is refused.** That follows from
  `play` refusing. None of the 3,846 does.
- **A move number may be a bare number or dots alone.** The PGN standard
  says so for a file being read: a move number is digits "followed by zero
  or more periods" (8.2.2), and a period "is a token by itself" (7). I
  checked the text on 2026-12-18. The same reading confirmed three things
  the code already did: lines of "less than 80 printing characters" when
  writing (8.2.1), comments in braces that do not nest (5), and a quote or a
  backslash in a tag behind a backslash (7).
- **The test on your games landed here and not in unit 5.** It was the
  check the reader most needed. Unit 5 is left with the scripted fixtures.

### Unit 5, as built (2026-12-18)

Three files in `crates/chessdown-node/__test__/fixtures/`, written by a test
in the core crate and held to it on every run. 137 tests pass in about two
seconds, five of them these. Formatting and Clippy are clean.

| File | What it holds |
| --- | --- |
| `games.tsv` | 30 scripted games, 158 commands. One line for each command: what was asked, what came of it, and the game after it, in fourteen fields with tabs between. The top of the file says what each field is |
| `games.pgn` | The same 30 games as each script leaves them, written out as one PGN, each named for its script |
| `starts.tsv` | The 960 starts: the number, the position, how many moves White has, and how many ways the first two moves can go |

`crates/chessdown/src/fixtures.rs` is the test. It holds the scripts, plays
them, and compares what it gets with the committed files line by line. A
difference fails with the file, the line, and both versions of it. After a
change that is meant, `CHESSDOWN_WRITE_FIXTURES=1 cargo test -p chessdown
fixtures` writes the files again.

What a script looks like, and what it says besides the moves:

```rust
Script {
  name: "fivefold-repetition",
  start: "start 518",
  steps: &[
    "play g1f3 g8f6 f3g1 f6g8",
    // … twice more, and then:
    "play g1f3 g8f6 f3g1 > ongoing",
    "play f6g8 > draw fivefold-repetition",
    "play e2e4 = game-over",
    "undo > ongoing",
    "redo > draw fivefold-repetition",
  ],
}
```

After ` = ` is what a step has to come to when it is refused, and after
` > ` the status the game then has to have. So the scripts carry
expectations written by hand, and a script that does not go as it says
fails before any file is looked at.

The games:

- **The seven shapes of castle**, each played, taken back and played again:
  the four of section 3, the rook landing where the king stood, the king
  crossing the rook, and the king landing where the rook stood.
- **The right to castle.** A rook that goes home brings no right back. A
  capture on a rook's square costs both sides one. No castle across an
  attacked square, and none when the rook is what shields the king.
- **Every way a game ends by itself**: mate, stalemate, bare kings, a lone
  knight, bishops on one color, fivefold repetition, seventy-five moves, and
  a mate on the move that fills that count. Beside them two that do not end
  it: bishops on both colors, and a position that comes again with other
  rights.
- **Pawns**: a promotion that takes and checks, one to a knight, taking in
  passing, not taking in passing with a pinned pawn, and the mate by taking
  in passing.
- **The record**: every refusal (`illegal`, `malformed`, `game-over`, and
  `nothing` for an undo or a redo with nothing to do), a move after an undo
  dropping what was undone, and `inspect` seeing a position and seeing none.
- **Starts**: one given as ordinary chess spells its rights, in which both
  sides castle with the rook alone, and the first and the last of the 960.

What was checked:

- **Stockfish 19 on the committed file itself.** Each of the 98 distinct
  positions in `games.tsv` is written back by Stockfish as the same FEN, has
  the same legal moves and the same answer to whether it is check. Each of
  the 77 moves played gives the FEN on its line. No move refused as illegal
  is among Stockfish's.
- **Stockfish on all 960 starts**: the same FEN, the same number of moves,
  and the same count two plies deep.
- **The file is enough to replay from.** One test reads nothing but each
  line's command and argument, does it, and comes to the line, which is what
  the other runtimes will do.
- **The PGN reads back**: `PgnReader` gives the 30 games with the starts,
  moves and endings the scripts left.
- **A hand edit to a committed file is caught**, with its line. A copy with
  Windows line ends still passes, since lines are what is compared.
- **Fifteen breaks to the core, all caught by these five tests alone.** The
  first run caught eleven of thirteen. One break of mine did not compile.
  The other showed that the only drawn-by-material game was two bare kings,
  so the knight and the two bishop games were added.

One mistake of my own on the way: a script started from a position with
Black in check and White to move. The position check refused it.

Where it departs from the plan:

- **No stale `play` among the scripts.** Staleness is the worker's check and
  not the game's (section 7), so the core cannot write a line for it. Every
  line carries the revision instead, and that is what the worker's test
  needs: send a `play` with the revision of an earlier line and expect
  `stale` and an unchanged game.
- **`starts.tsv` holds counts and not a first ply.** A line of twenty moves
  for each start says less about a runtime's move generation than the count
  two plies deep does, and takes more room.
- **`games.pgn` was not in the plan.** The binding has a `pgn` method, and
  this holds every runtime's to the same text.
- **`malformed` comes before `game-over`.** A move that is no move is called
  that even when the game has ended. The checkmate script pins it, so the
  binding has to check in that order.
- **The words in the file are the file's own**: `game-over`, `draw
  fivefold-repetition`, `castle king g1 h1 f1`. Whatever the binding names
  its values, each runtime's replay turns them into these.

For unit 6: the replay in TypeScript reads a line, does its first two fields
to a `ChessDown`, writes the fourteen fields from the snapshot or the view,
and compares strings. It never has to parse fields 3 to 14.

### Unit 6, as built (2026-12-18)

The napi-rs binding, in `crates/chessdown-node`. 64 tests pass against the
native addon and 8 against the WASI fallback. The tests typecheck against
the generated declarations, and oxlint, oxfmt, rustfmt and Clippy are clean.

| File | What it holds |
| --- | --- |
| `src/lib.rs` | The class `ChessDown` and the five functions that need no game |
| `src/types.rs` | Every value that crosses to JavaScript, and how each is made from the library's own |
| `src/square.rs` | The 64 squares as a string enum, which is what makes `Square` a union in TypeScript |
| `__test__/chess-test.ts` | `ChessTest extends WorkupService`: reads the three fixtures, plays a scripted game through a build, and writes each line from what the build answers |
| `__test__/index.spec.ts` | The native tests |
| `__test__/wasi.spec.ts` | The same fixtures under `NAPI_RS_FORCE_WASI=error`. It skips itself when the native addon is loaded |
| `index.d.ts`, `chessdown-node.wasi.d.cts` | Generated. Not ignored, as MimeDown's are not |

Your `workup.ts` is as it was. `ChessTest` extends it the way `MimeTest`
extends MimeDown's.

What the declarations came out as:

```ts
class ChessDown {
  static start(id: number): ChessDown
  static fromFen(fen: string): ChessDown
  play(uci: string): Play
  undo(): GameSnapshot
  redo(): GameSnapshot
  snapshot(): GameSnapshot
  inspect(ply: number): PositionView | null
  pgn(tags?: Array<PgnTag> | undefined | null): string
  line(moves: Array<string>): Line
  perft(depth: number): number
  perftAsync(depth: number): Promise<number>
  static startFen(id: number): string
  static scharnaglOf(fen: string): number | null
}

function startFen(id: number): string
function scharnaglOf(fen: string): number | null
function line(fen: string, moves: Array<string>): Line
function perft(fen: string, depth: number): number
function perftAsync(fen: string, depth: number): Promise<number>

type Play =
  | { type: 'played'; snapshot: GameSnapshot }
  | { type: 'rejected'; reason: Rejection }      // 'malformed' | 'illegal' | 'gameOver'
type Status =
  | { type: 'ongoing' }
  | { type: 'checkmate'; winner: Color }
  | { type: 'draw'; reason: DrawReason }
type MoveKind =
  | { type: 'normal' }
  | { type: 'enPassant'; pawn: Square }
  | { type: 'castle'; wing: Wing; kingTo: Square; rookFrom: Square; rookTo: Square }
type Line =
  | { type: 'described'; moves: Array<Described> }
  | { type: 'rejected'; reason: Rejection; index: number; moves: Array<Described> }
```

`GameSnapshot`, `PositionView` and `Described` are as section 5 sketched
them, with the differences listed below. `Square` is the union of the 64
names, so the string enum of 64 that section 12 doubted does generate.

What the tests settle:

- **Every scripted game, line for line.** Each of the 30 games of
  `games.tsv` is its own test. The replay does what a line's first two
  fields say and writes the fourteen fields from the snapshot or the view,
  so a wrong value anywhere in either shows as a line that differs.
- **The PGN.** The 30 games written out by the binding are `games.pgn`.
- **All 960 starts**: `startFen`, `scharnaglOf`, the `startId` of a game
  begun there, how many moves it has, and `perft` at one and two plies.
- **The shapes themselves.** Whole objects are compared for a castle and for
  a promotion that takes: every field, with `null` where there is nothing.
- **All 64 square names** agree with the move's own text. The scripted games
  touch only some of them.
- **What is thrown and what is answered.** A start numbered 960, -1, 518.5,
  `NaN` or `Infinity` throws, as do a FEN that holds no position, a ply or a
  depth that is no whole number. A move that cannot be played does not
  throw: it comes back `rejected`, with `malformed` before `gameOver`.
- **`perft`** gives the published counts for ordinary chess and for the
  position known as Kiwipete, and `perftAsync` gives the same from a
  promise. What is wrong with its arguments is thrown where they are passed
  and not from the promise.
- **The WASI build is the same game.** Under the forced fallback the loader
  loads `wasm32-wasi` and not the native addon, and the same three fixtures
  hold, with `perftAsync` run on a worker thread.
- **The types refuse what they should.** A throwaway file with seven wrong
  uses got seven errors from `tsc`: a snapshot read off an unplayed move, a
  winner read off any status, `"i9"` as a square, and so on.

**Every function is on the class as well**, which was your call on
2026-12-19. The three that are asked about a position are methods of a game
and answer about the position the game has reached: `game.line(moves)`,
`game.perft(depth)` and `game.perftAsync(depth)`. The two that are asked
about no position are on the class itself: `ChessDown.startFen(id)` and
`ChessDown.scharnaglOf(fen)`. The functions stay as they were.

`game.perftAsync` took a second try, and what it showed is worth keeping.
napi-rs 3.17 keeps a class instance borrowed for as long as an `AsyncTask`
that one of its methods handed back is unsettled. So the first version
refused a `play` made while a count was running, with "the same native
value cannot be borrowed mutably while another borrow is active". The test
that plays on during a count caught it. That hold is right for work that
reads the instance. This work reads a copy of one position, so the method
now starts it itself with `Env::spawn`, which napi-rs documents as taking no
hold, and hands back the promise. The game is free as soon as the call
returns, and the count is of the position it was asked about. Any later
method that returns a promise from a game has the same choice to make.

I broke the binding on purpose 34 ways, with a rebuild for each: 29 before
the class took on the functions, and 5 after, which were all caught. Of the
29, 27 were
caught as the tests first stood. One showed a gap: nothing checked that
`startFen` is still the start once moves are played, and there is a test
now. The other cannot be caught: it lets 960 past the first check on a
start's number, and the second check behind it refuses 960 all the same.

Where it departs from the sketch in section 5:

- **What may be missing is `null`, and not left out.** `captured: Role |
  null`, `lastMove: Described | null`, `startId: number | null`. MimeDown's
  objects do the same.
- **One type for a move, `Described`, with `fen` always there.** The sketch
  had `Played` extend it. A legal move not yet played says what position it
  would give, which costs a short string each.
- **`wing`, not `side`**, with the values `king` and `queen`, as the core
  and the fixtures have it.
- **`undo` and `redo` give back the snapshot.** With nothing to take back or
  put back it is the same snapshot, revision included.
- **`pgn` takes a list of `{ name, value }`.** That is the core's own list,
  in order. An object keyed by tag name would lose the order of the tags
  beyond the seven.
- **`line` answers with a refusal too.** An engine's line can be for a
  position the game has left, so a move in it that cannot be played comes
  back as `rejected` with the index of the move and the moves before it. A
  FEN that holds no position is thrown, since the caller made it.
- **`perft` gives a number.** A count past what a number holds exactly is
  refused. That is twelve plies deep from the start, which nobody waits for.
- **No importer.** `PgnReader` stays in the core. The app has not asked to
  load a game from a PGN.

Sizes, for the record: the arm64 macOS addon is 633 KB and the WASI build
333 KB.

Not done here, and not in this unit's plan: `benchmark/bench.ts`, which the
`bench` script names, and a README for the package.

### Unit 7, as built (2026-12-19)

`@d0paminedriven/chessdown-wasm`, in `crates/chessdown-node/wasm`, built
after `mimedown-node/wasm` as you asked. 33 tests pass: ten for each of the
two builds in Node, one for the worker-runtime entry, four for the manifest
and eight for the worker on a page in Chrome. The three typechecks, oxfmt
and Clippy are clean.

What is MimeDown's, with only the name changed:

- **The manifest**: the same entries (`.`, `./threads`, `./threadless`,
  `./workerd`, `./wasm`, `./wasm.wasm`, `./worker`), the same list of files,
  and the same three dependencies at the versions the napi tool writes.
- **`tsconfig.json`, `tsdown.config.ts` and `__test__/manifest.spec.ts`.**
  Each is MimeDown's but for the name, and for how this repository's
  formatter orders and spaces imports.
- **How it is built**: the scripts the scaffold already had. `yarn
  build:all:chessdown` builds the addon, the WASI fallback, both builds of
  this package and the worker.
- **The files git keeps and the files it ignores**, name for name, but for
  one: there is no `src/buffer.ts`. That file stands in for `Buffer` where
  a build gives bytes back. This build gives none, and the worker runs on
  a page without it.
- **The worker's messages**: `call`, and `ready`, `broken`, `answer` and
  `failed`, each call and each answer typed by its verb. The worker loads
  the build without threads through the `workerd` entry, takes calls made
  before it has loaded, and compiles from a server that does not call the
  file `application/wasm`.
- **The client's shape**: `ready`, `terminate()`, one map of waiting calls
  for each verb, and a constructor that takes where the worker is served
  from.

What a game needed that a file does not:

- **The verbs come from the class.** MimeDown's are its functions that have
  an `Async` twin. Here `protocol.ts` reads them off `ChessDown` as the
  build declares it: the verbs on the class that give a game back begin
  one (`start`, `fromFen`), the others on the class need none (`startFen`,
  `scharnaglOf`), and the rest are a game's own. Putting every function on
  the class in unit 6 is what makes this one source.
- **The worker holds one game.** A verb that begins a game puts it in the
  place of the one held and answers with its first snapshot, since a game
  cannot cross to the page. A game that cannot be begun leaves the one that
  was there. A game's verb asked before any game has begun is rejected.
- **Every snapshot says which game it is of.** The client names each game
  as it begins it and the worker puts the name, `gameId`, on every snapshot
  it gives, beside the game's own `revision`.
- **`play` takes what the move is meant for.** A second argument, which can
  be the snapshot the move was decided on. If the worker's game is not that
  game in that state the answer is `{ type: "rejected", reason: "stale" }`
  and nothing is played. That is the overview's last test: the previous
  opponent's reply never lands on the new board.
- **`perftAsync` is answered by `perft`.** The worker is already off the
  page's thread, so the twin that counts at once is the one it runs. That
  is MimeDown's rule for every verb, kept for the one pair there is.

What the tests settle:

- **Both builds are the same game.** Each is held to the three fixtures as
  the native addon is: every scripted game line for line, the PGN, and all
  960 starts. Each is imported by the name a caller would use.
- **The worker gives what the build gives.** The page plays all 30 scripted
  games through `ChessWorker` and reports, for each of the 158 lines, what
  the verb answered and the game as it then stood. That is held against
  the same build in Node, object for object, with every `gameId` taken off
  and counted: one on each snapshot, one name through each game.
- **Stale moves.** A move meant for the game's state is played. A reply
  decided on the snapshot that move gave is played. A move decided on a
  state the game has left is `stale`. After a new game is begun, a move
  meant for the old game is `stale` and the new game's revision is still 0.
- **The page stays free.** While the worker counted five plies deep six
  times, about a second in all, a 5 ms timer on the page fired some 210
  times.
- **The rest of MimeDown's page tests**, with a chess verb in each: a call
  made before the worker has loaded, a page that is not isolated, a
  caller's mistake rejected with the build's own message, calls after
  `terminate()` rejected, and a server that sends the `.wasm` untyped.

I broke the worker and its client on purpose 14 ways, with a rebuild and a
run in Chrome for each. 13 were caught. The one that was not sent revision
0 with every move that said what it was meant for, and no test played such
a move from any later state. One does now.

Sizes: the package is 533 kB packed, 21 files. Each build is about 0.3 MB,
and the worker's script is 513 kB, 90 kB gzipped.

Three things to know:

- **oxlint warns three times** about `typeof import("…")`, twice in files I
  wrote after MimeDown's and once in a generated one. They are warnings,
  and the command exits 0.
- **The README has no CI badge.** There is no workflow to point it at
  until unit 8.
- **`engines` says Node 24 or later**, as the main package does. MimeDown's
  says 26, for a fault in Node 24 that a very large function of its PDF
  reader brings out. Nothing here is like it, but I have run only Node 26.

### Unit 8, as built (2026-12-19)

The workflow and what it runs, after MimeDown's. Nothing here has been
pushed, so it has not run on GitHub. What could be run here was.

| File | What it is |
| --- | --- |
| `.github/workflows/chessdown-node.yml` | The triggers and the ten jobs: `plan`, `lint`, `build`, `build-freebsd`, `test-host`, `test-docker`, `test-wasi`, `wasm`, `publish`, `publish-wasm` |
| `crates/chessdown-node/ci/matrix.ts` | Reads `napi.targets` and prints where each target is built and tested. A target with no plan fails the run with its name |
| `ci/setup`, `ci/build`, `ci/build-freebsd`, `ci/test`, `ci/wasm`, `ci/publish`, `ci/publish-wasm` | The composite actions, one for each thing a job does |

`matrix.ts` and the seven actions are MimeDown's with the name changed.
One word differs in `matrix.ts`: a `let` that oxlint warned about is a
`const`. The workflow differs in three places:

- **What it watches**: the two crates, the Cargo and Yarn manifests and
  lockfiles, `.yarnrc.yml`, `rustfmt.toml` and the workflow itself. The
  actions and the matrix script are inside the binding's crate, so they are
  watched with it.
- **The lint job.** It checks Rust formatting, runs Clippy and the Rust
  tests as the binding builds the library and again with every feature, and
  then runs the deep counts in an optimized build: Stockfish's perft
  numbers and all 960 starts against `cozy-chess`. The fixture tests are
  among the Rust tests, so a committed fixture that no longer matches the
  scripts fails here.
- **The wasm job runs on Node 24 and 26.** MimeDown's runs on 26 alone, for
  a fault its PDF reader brings out in 24. This package says 24 or later,
  so its floor is tested. The run on 26 keeps what it built for publishing.

`version.sh` needed nothing: you had already cut it down to `chessdown` and
its four files. Run on the version they are at, it says so and changes
nothing.

What was run here, in a clean copy of exactly the files git would hold, 101
of them, with no build output and none of your games:

- **The lint job's Rust steps**, all six, from a lock file resolved fresh.
  With no games in the copy, the test that replays them says it found none
  and passes.
- **The build job for this Mac's target**, with its tests: 64 pass. The
  tests typecheck against the declarations that build wrote.
- **The WASI job**: the build, and 8 tests under the forced fallback.
- **The wasm job**: both builds, the worker, the typecheck, 33 tests with
  the page in Chrome, and the list of what would be published: 21 files,
  533 kB. Its tests pass with no native addon present, as they have to: the
  job builds none.
- **The publish action up to where it would publish.** The tool makes the
  thirteen per-platform folders and takes this run's loader. Given only the
  two builds this Mac can make, it refuses, naming the eleven missing.
  Given stand-ins for those, it moves each into its folder. The main
  package would publish four files.
- **Node 24**, in a Linux container: all 72 tests of the main suite against
  the WASI build, and the wasm package's 25 that need no browser.

And without a copy:

- **The plan.** `matrix.ts` plans all thirteen targets: twelve built on
  runners and FreeBSD in its virtual machine, two tested on Windows hosts,
  four in containers with the reference target on Node 24 as well, the
  macOS one by the job that builds it, and the WASI one by its own job.
- **Whether a run goes on.** In a scratch repository: a commit named
  `chessdown@0.1.0` goes on, one named for another package stops at the
  plan, and an ordinary commit and a run started by hand go on.
- **Whether a commit publishes.** The script both publish actions decide
  with, run on eight cases each. It releases only for a subject that is
  exactly `chessdown@` and the version in the manifest, on a run allowed to
  release. A version with a prerelease part goes out as `next`. A subject
  that names another version, or says more after the version, is an error
  and publishes nothing.
- **The files themselves.** All eight parse, every local action a job uses
  is there and is given the inputs it asks for, every job a job waits on
  exists, and every script a step runs is in `package.json`.

Things to know before the first push:

- **`Cargo.lock` is not in the repository**, here as in AssetDown: the
  `.gitignore` you brought over has it. So each run resolves the Rust
  dependencies afresh, and the workflow's `Cargo.lock` path never fires.
- **Publishing needs an `NPM_TOKEN` secret** in the repository on GitHub.
  Without one a release commit fails at the publish step and says why.
- **The workflow runs on a push or a pull request to `main`**, or by hand.
  This work is on `dev` and uncommitted.
- **You turned off oxlint's `consistent-type-imports`** in both configs
  while I was on unit 7, which was what the three warnings were. With that
  and the one `const`, oxlint says nothing at all.
- **An oxfmt check is not in the lint job**, as it is not in MimeDown's.
  It would fail today on `__test__/workup.ts`, `oxlint.config.ts` and
  `package.json`, which are as you wrote them, and on generated
  declarations.

## 11. The scaffold, as I found it

Small things, none urgent.

- **`rustfmt.toml` sets `trailing_comma = "Never"`, which stable rustfmt
  ignores.** `cargo fmt --check` on 1.100.0 prints "unstable features are
  only available in nightly channel". AssetDown has the same line, and its
  Rust keeps its trailing commas. Remove the line or accept the commas.
- **`crates/chessdown-node/package.json` has scripts for files that don't
  exist yet:** `bench` wants `benchmark/bench.ts`, `test:wasi` wants
  `__test__/wasi.spec.ts`. Expected at this stage. `lint-staged` is installed
  with no config.
- **`.gitignore` carries AssetDown's entries** for `pdfdown-node` and
  `tiffdown-node`. Lines 142 to 150 are indented, and git reads the spaces as
  part of each pattern, so they ignore nothing. I checked with
  `git check-ignore`. The binding's own `.gitignore` is what covers
  `index.js`.
- **`crates/chessdown/Cargo.toml` has no `description` or `repository`.**
  Only matters if the crate is ever published to crates.io (row 18).
- **`version.sh`.** The overview already has this one.

CI has less to do than MimeDown's. There are no parser crates to watch and no
system libraries, so every target in `napi.targets` should be a plain cross
build. [`matrix.ts`][matrix] already plans every target the scaffold lists.

## 12. Not verified

- **What [`perft.sh`][perft] holds.** I still have not opened it. The counts
  in unit 2 came from `go perft` in the app's Stockfish, and the six standard
  ones are the published numbers.
- **That 256 moves is enough.** 218 is the largest count known for a legal
  position, and unit 2 refuses pieces no game could leave. Nobody has proved
  218 is the most, as far as I know.
- **The workflow on GitHub.** Nothing has been committed or pushed, so no
  job has run on a runner. What "Unit 8, as built" lists was run here.
- **The native addon anywhere but this Mac.** It is built and tested as an
  arm64 macOS addon. The other eleven native targets in `napi.targets` have
  not been built: the workflow is what builds them. The two WebAssembly
  builds have also run on Linux arm64, in a container, under Node 24.
- **The page test under Node 24.** The wasm job runs on Node 24 as well as
  26. Every suite but the one that drives Chrome has passed on 24.
- **Any browser but Chrome.** The worker runs on a page in the Chrome on
  this machine. Firefox and Safari have not loaded it. Nor has a bundler
  been given the worker's file, the build with threads been put on a page,
  or the `workerd` entry been run inside a worker runtime: it is tested in
  Node.
- **Rayon on the threadless WASM build.** Not needed while the binding
  leaves `parallel` off.
- **chess.com's insufficient material list.** From memory it includes two
  knights against a bare king, which ours does not. Your games do not say:
  the one game drawn that way is drawn on our board too, and no game went on
  past a position ours calls drawn.
- **A PGN from anywhere but chess.com.** The reader is tested on files I
  wrote by hand and on your games. I have not fed it a Lichess export or a
  file from a database. Two things it does not know and would refuse as
  moves it cannot read: the standard's escape, by which a line that begins
  with `%` is ignored (section 6), and `e.p.` written after a move.
- **`chess-startpos-rs` at run time.** I read its source and its test names.
  I did not compile it or run it against `cozy-chess`.

[overview]: ./overview.md
[game]: https://github.com/DopamineDriven/portfolio-2025/blob/2310a6b87e13b9dbb1aff0cb83a11814d82dc593/apps/chess-v2/src/hooks/use-game-state.ts
[board]: https://github.com/DopamineDriven/portfolio-2025/blob/2310a6b87e13b9dbb1aff0cb83a11814d82dc593/apps/chess-v2/src/ui/chessboard/index.tsx
[engine]: https://github.com/DopamineDriven/portfolio-2025/blob/2310a6b87e13b9dbb1aff0cb83a11814d82dc593/apps/chess-v2/src/utils/engine.ts
[score]: https://github.com/DopamineDriven/portfolio-2025/blob/2310a6b87e13b9dbb1aff0cb83a11814d82dc593/apps/chess-v2/src/utils/stockfish-analysis.ts
[analysis]: https://github.com/DopamineDriven/portfolio-2025/blob/2310a6b87e13b9dbb1aff0cb83a11814d82dc593/apps/chess-v2/src/contexts/stockfish-analysis-context.tsx
[mime-binding]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/src/lib.rs
[wasm-exports]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/wasm/package.json
[browser]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/wasm/__test__/browser.spec.ts
[matrix]: https://github.com/DopamineDriven/assetdown/blob/main/crates/mimedown-node/ci/matrix.ts
[perft]: https://github.com/official-stockfish/Stockfish/blob/master/tests/perft.sh
