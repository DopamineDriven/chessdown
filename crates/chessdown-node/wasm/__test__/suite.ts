import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { Rm } from "@d0paminedriven/type-utils/utils";
import { ChessTest } from "@/__test__/chess-test.ts";

/** What the package exports, as a caller of it sees. */
type Root = typeof import("@d0paminedriven/chessdown-wasm");

/** Either build: the same verbs, and its own name for itself. */
type Binding = Rm<Root, "__napiBindingTarget"> & {
  readonly __napiBindingTarget: "wasm32-wasi" | "wasm32-wasip1";
};

/**
 * The WebAssembly package: the verbs of the main one, with no native addon
 * behind them and no entry that looks for one.
 *
 * It holds two builds, and this asks the same of both. The one with threads
 * is what a caller in Node gets from the package's name. The one without is
 * what a page or a worker with no shared memory can run, and is the
 * package's `threadless` entry. Each is imported by the name a caller would
 * use, so the package's own map of entries is what finds it.
 *
 * The rules are the same Rust compiled another way, so what each build is
 * held to is the fixtures the core writes: every scripted game line for
 * line, the games written out, and every start.
 */
export function wasmSuite(
  binding: Binding,
  flavor: Binding["__napiBindingTarget"]
) {
  const { ChessDown, line, perft, perftAsync, scharnaglOf, startFen } = binding;
  const chessTest = new ChessTest();

  describe(`the WebAssembly package (${flavor})`, () => {
    const games = chessTest.games;

    it(
      "should be the build it is said to be, and never a native addon",
      {},
      () => {
        assert.notEqual(binding.__napiBindingTarget, "native");
        assert.equal(binding.__napiBindingTarget, flavor);
      }
    );

    it("should come to every line of every scripted game", {}, () => {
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
      const written = games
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

    it("should tell a castle in full", {}, () => {
      const game = ChessDown.fromFen("4k3/8/8/8/8/8/8/6KR w H - 0 1");
      const played = game.play("g1h1");
      assert.ok(played.type === "played");
      assert.deepEqual(played.snapshot.live.lastMove, {
        uci: "g1h1",
        san: "O-O",
        from: "g1",
        to: "h1",
        piece: "king",
        captured: null,
        promotion: null,
        kind: {
          type: "castle",
          wing: "king",
          kingTo: "g1",
          rookFrom: "h1",
          rookTo: "f1"
        },
        fen: "4k3/8/8/8/8/8/8/5RK1 b - - 1 1"
      });
    });

    it("should answer from the class as from the functions", {}, () => {
      assert.equal(ChessDown.startFen(518), startFen(518));
      assert.equal(ChessDown.scharnaglOf(startFen(959)), 959);
      const game = ChessDown.start(518);
      assert.equal(game.perft(3), 8902);
      assert.equal(game.play("e2e4").type, "played");
      const fen = game.snapshot().live.fen;
      assert.equal(game.perft(2), perft(fen, 2));
      assert.deepEqual(
        game.line(["e7e5", "g1f3"]),
        line(fen, ["e7e5", "g1f3"])
      );
    });

    it("should give the same count from its promise", {}, async () => {
      const start = startFen(518);
      assert.equal(await perftAsync(start, 4), 197281);
      // A game goes on while a count of it is made, and the count is of where it stood.
      const game = ChessDown.start(518);
      const counting = game.perftAsync(4);
      assert.equal(game.play("e2e4").type, "played");
      assert.equal(await counting, 197281);
    });

    it("should give back a refusal for a move, and not throw", {}, () => {
      const game = ChessDown.start(518);
      assert.deepEqual(game.play("e2e5"), {
        type: "rejected",
        reason: "illegal"
      });
      assert.deepEqual(game.play("e2e9"), {
        type: "rejected",
        reason: "malformed"
      });
      assert.equal(game.snapshot().revision, 0);
    });

    it("should refuse what a caller got wrong, where it was passed", {}, () => {
      const wrong = { code: "InvalidArg" };
      const start = startFen(518);
      assert.throws(() => ChessDown.start(960), wrong);
      assert.throws(() => ChessDown.fromFen("not a position"), wrong);
      assert.throws(() => startFen(518.5), wrong);
      assert.throws(() => scharnaglOf("not a position"), wrong);
      assert.throws(() => ChessDown.start(518).inspect(0.5), wrong);
      assert.throws(() => line("not a position", []), wrong);
      assert.throws(() => perft(start, -1), wrong);
      // The promise verb throws it at the call too, and not from the promise.
      assert.throws(() => perftAsync(start, 1.5), wrong);
      assert.throws(() => ChessDown.start(518).perftAsync(1.5), wrong);
    });

    it("should take many calls at once", {}, async () => {
      // More waiting than any pool of workers has hands, and with no pool at all.
      const start = startFen(518);
      const answers = await Promise.all(
        Array.from({ length: 64 }, () => perftAsync(start, 3))
      );
      for (const answer of answers) assert.equal(answer, 8902);
    });
  });
}
