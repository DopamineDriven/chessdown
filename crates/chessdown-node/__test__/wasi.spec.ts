import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { ChessTest } from "@/__test__/chess-test.ts";
import {
  ChessDown,
  __napiBindingTarget,
  line,
  perft,
  perftAsync,
  scharnaglOf,
  startFen
} from "@/index.js";

/**
 * The WebAssembly build.
 *
 * `yarn test:wasi` sets `NAPI_RS_FORCE_WASI=error`, which makes the generated loader require
 * the wasm binding and throw when there is none. Under plain `yarn test` the native addon
 * loads and this suite skips itself.
 *
 * The rules are the same Rust compiled another way, so what is held here is the same
 * fixtures: every scripted game line for line, and every start.
 */
const chessTest = new ChessTest();
const skip =
  __napiBindingTarget === "native"
    ? "the native addon is loaded; run yarn test:wasi"
    : false;

describe("wasm32-wasi build", { skip }, () => {
  it("should load the wasm32-wasi binding and not the native addon", {}, () => {
    assert.equal(__napiBindingTarget, "wasm32-wasi");
  });

  it("should come to every line of every scripted game", {}, () => {
    const games = chessTest.games;
    assert.ok(games.length > 0);
    for (const scripted of games) {
      for (const { line, expected, actual } of chessTest.replay(
        ChessDown,
        scripted
      ).lines) {
        assert.equal(actual, expected, `games.tsv line ${line}`);
      }
    }
  });

  it("should write the games out as the core writes them", {}, () => {
    const written = chessTest.games
      .map((scripted) =>
        chessTest
          .replay(ChessDown, scripted)
          .game.pgn([{ name: "Event", value: scripted.name }])
      )
      .join("\n");
    assert.equal(written, chessTest.pgn);
  });

  it("should set up and count every start as the core does", {}, () => {
    const starts = chessTest.starts;
    assert.equal(starts.length, 960);
    for (const { id, fen, moves, replies } of starts) {
      assert.equal(startFen(id), fen, `start ${id}`);
      assert.equal(scharnaglOf(fen), id, `start ${id}`);
      assert.equal(perft(fen, 1), moves, `start ${id}`);
      assert.equal(perft(fen, 2), replies, `start ${id}`);
    }
  });

  it("should give back a refusal and throw for a caller's mistake", {}, () => {
    const game = ChessDown.start(518);
    assert.deepEqual(game.play("e2e5"), {
      type: "rejected",
      reason: "illegal"
    });
    assert.throws(() => ChessDown.start(960), /a whole number from 0 to 959/);
    assert.throws(() => ChessDown.fromFen("not a position"), /six fields/);
  });

  it("should tell a line of moves without a game", {}, () => {
    const told = line(startFen(518), ["e2e4", "e7e5", "g1f3"]);
    assert.deepEqual(
      told.moves.map((move) => move.san),
      ["e4", "e5", "Nf3"]
    );
  });

  // On wasm the promise form runs on a worker thread over shared memory.
  it("should count off the main thread as it does on it", {}, async () => {
    assert.equal(await perftAsync(startFen(518), 4), 197281);
  });

  it("should answer from the class as from the functions", {}, async () => {
    assert.equal(ChessDown.startFen(518), startFen(518));
    assert.equal(ChessDown.scharnaglOf(startFen(959)), 959);
    const game = ChessDown.start(518);
    assert.equal(game.perft(3), 8902);
    const counting = game.perftAsync(4);
    assert.equal(game.play("e2e4").type, "played");
    assert.equal(await counting, 197281);
    assert.deepEqual(
      game.line(["e7e5", "g1f3"]),
      line(game.snapshot().live.fen, ["e7e5", "g1f3"])
    );
  });
});
