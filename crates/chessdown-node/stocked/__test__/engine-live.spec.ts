import assert from "node:assert/strict";
import { after, describe, it } from "node:test";
import { ChessDown, Engine } from "@/stocked/index.js";

/**
 * A real engine, where there is one.
 *
 * Everything else here runs no engine: what an engine wrote was recorded once and is
 * replayed. This is the one place the real thing is asked, and it runs only where a host
 * has said which engine to ask, with `CHESSDOWN_ENGINE`: a program, or a file of JavaScript
 * that is run with Node, such as Stockfish built as WebAssembly. With nothing said, as on
 * every runner that builds this package, it says so and passes.
 *
 * What is held here is what any strong engine does. No score and no chosen move is: those
 * are the engine's own, and another build gives others.
 */
const named = process.env.CHESSDOWN_ENGINE;
const skip =
  named === undefined || named === ""
    ? "no engine was named: set CHESSDOWN_ENGINE to a program or to a .js file of one"
    : false;

/** White mates with the rook. */
const mateInOne = "6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1";

describe("a real engine", { skip }, () => {
  // A suite that is skipped is not run, so this starts an engine only where one was named.
  const engine = new Engine();
  after(() => engine.close());

  it("should say who it is and that it plays Chess960", {}, async () => {
    const { name, options } = await engine.ready();
    assert.ok(name !== null && name.length > 0);
    assert.deepEqual(
      options.find((option) => option.name === "UCI_Chess960")?.kind.type,
      "check"
    );
    assert.equal(engine.fitOptions({}), null);
  });

  it(
    "should search a start that is not ordinary chess to a depth",
    {},
    async () => {
      const game = ChessDown.start(425);
      for (const move of ["f1g3", "f8g6"]) game.play(move);
      const snapshot = game.snapshot();
      const lines = Array.of<number>();
      const answered = await engine.ask(
        game,
        { gameId: "live", limit: { depth: 8 }, options: { wdl: true } },
        ({ analysis }) => {
          // Every move of every line can be played: a castle written as an engine not set
          // for Chess960 writes it would stop the line short.
          assert.equal(analysis.line.length, analysis.lineUci.length);
          lines.push(analysis.depth ?? 0);
        }
      );
      assert.ok(answered != null);
      assert.deepEqual(answered.asked, {
        gameId: "live",
        revision: 2,
        ply: 2,
        fen: snapshot.live.fen
      });
      assert.ok(answered.answer.type === "found");
      const { analysis, engine: by } = answered.answer;
      assert.equal(by, (await engine.ready()).name);
      assert.equal(analysis.depth, 8);
      assert.equal(analysis.bound, "exact");
      assert.ok(analysis.evaluation !== null && analysis.odds !== null);
      assert.equal(
        analysis.odds.white + analysis.odds.draw + analysis.odds.black,
        1000
      );
      // The move it would play is one the position allows.
      assert.ok(
        snapshot.live.legalMoves.some((move) => move.uci === analysis.best?.uci)
      );
      assert.ok(lines.includes(8));
    }
  );

  it("should find a mate and say whose it is", {}, async () => {
    const answered = await engine.ask(ChessDown.fromFen(mateInOne), {
      gameId: "mate",
      limit: { depth: 6 }
    });
    assert.ok(answered?.answer.type === "found");
    assert.deepEqual(answered.answer.analysis.evaluation, {
      type: "mate",
      winner: "white",
      moves: 1
    });
    assert.equal(answered.answer.analysis.best?.san, "Ra8#");
  });

  it("should end a search at the first of its limits", {}, async () => {
    const began = performance.now();
    const answered = await engine.ask(ChessDown.start(518), {
      gameId: "limits",
      limit: { depth: 60, moveTimeMs: 300 },
      fresh: true
    });
    assert.ok(answered?.answer.type === "found");
    // The time ran out long before the depth, and how deep it got says so.
    assert.ok((answered.answer.analysis.depth ?? 60) < 60);
    assert.ok(performance.now() - began < 5000);
  });

  it("should stop a search that is taken back, and go on", {}, async () => {
    const told = Promise.withResolvers<void>();
    const taken = new AbortController();
    const began = performance.now();
    const asking = engine.ask(
      ChessDown.start(518),
      { gameId: "taken", limit: { moveTimeMs: 60_000 } },
      () => told.resolve(),
      taken.signal
    );
    await told.promise;
    taken.abort();
    assert.deepEqual((await asking)?.answer, { type: "cancelled" });
    // The stopped search's best move was waited for, and the next request is answered.
    const next = await engine.ask(ChessDown.start(518), {
      gameId: "taken",
      limit: { depth: 4 }
    });
    assert.ok(next?.answer.type === "found");
    assert.equal(next.answer.analysis.depth, 4);
    assert.ok(performance.now() - began < 10_000);
  });

  it(
    "should refuse a setting the engine does not take, and take one it does",
    {},
    async () => {
      const { options } = await engine.ready();
      const threads = options.find((option) => option.name === "Threads")?.kind;
      assert.ok(threads?.type === "spin" && threads.max !== null);
      const game = ChessDown.start(518);
      const refused = await engine.ask(game, {
        gameId: "set",
        limit: { depth: 4 },
        options: { threads: threads.max + 1 }
      });
      assert.ok(refused?.answer.type === "failed");
      assert.partialDeepStrictEqual(refused.answer.failure, {
        type: "outOfRange",
        option: "Threads",
        max: threads.max
      });
      // Held to a rating, it still plays a move the position allows.
      const held = await engine.ask(game, {
        gameId: "set",
        limit: { depth: 6 },
        options: { elo: 1500 }
      });
      assert.ok(held?.answer.type === "found");
      assert.ok(
        game
          .snapshot()
          .live.legalMoves.some(
            (move) =>
              held.answer.type === "found" &&
              move.uci === held.answer.analysis.best?.uci
          )
      );
    }
  );

  it("should answer a game that is over without asking", {}, async () => {
    const answered = await engine.ask(
      ChessDown.fromFen("R5k1/5ppp/8/8/8/8/8/4K3 b - - 1 1"),
      { gameId: "over", limit: { depth: 6 } }
    );
    assert.deepEqual(answered?.answer, {
      type: "over",
      status: { type: "checkmate", winner: "white" },
      evaluation: { type: "mate", winner: "white", moves: 0 }
    });
  });
});
