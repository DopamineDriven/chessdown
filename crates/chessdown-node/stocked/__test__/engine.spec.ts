import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";
import { ChessTest } from "@/__test__/chess-test.ts";
import { SessionTest } from "@/__test__/session-test.ts";
import { ChessDown, Engine, Session } from "@/stocked/index.js";

/**
 * The package with an engine in it, held to a stand-in for one.
 *
 * `fake-engine.mjs` is a program that is talked to in lines, as an engine is. It writes
 * what Stockfish wrote in the recorded conversations and refuses a line that is not the
 * one the recording says it was sent. So these run everywhere and run no engine. The
 * same things asked of Stockfish itself are in `engine-live.spec.ts`.
 *
 * The package is everything the base package is, built another way, so it is held to the
 * base package's fixtures as well.
 */
const chessTest = new ChessTest();
const sessionTest = new SessionTest();
const fake = fileURLToPath(new URL("./fake-engine.mjs", import.meta.url));

/** The stand-in, doing one of the things it does. */
function standIn(...how: string[]) {
  return { command: process.execPath, args: [fake, ...how] };
}

/** Start 425 after two moves, which the stand-in's own lines are about. */
function game() {
  const game = ChessDown.fromFen(
    "rnqbbnkr/pppppppp/8/8/8/8/PPPPPPPP/RNQBBNKR w HAha - 0 1"
  );
  for (const move of ["f1g3", "f8g6"])
    assert.equal(game.play(move).type, "played");
  return game;
}

describe("what the base package has", () => {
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

  it(
    "should come to every line of every conversation with an engine",
    {},
    () => {
      const sessions = sessionTest.sessions;
      assert.equal(sessions.length, 5);
      for (const scripted of sessions) {
        for (const { line, expected, actual } of sessionTest.converse(
          { ChessDown, Session },
          scripted
        )) {
          assert.deepEqual(actual, expected, `sessions.tsv line ${line}`);
        }
      }
    }
  );
});

describe("an engine at the end of a pipe", () => {
  for (const name of ["a-session", "a-session-with-several-limits"]) {
    it(`should have ${name} again, line for line`, {}, async () => {
      const scripted = sessionTest.sessions.find((one) => one.name === name);
      assert.ok(scripted !== undefined);
      // Everything the recording says a caller was told, in the order it was told.
      const expected = scripted.said
        .flatMap((said) => said.expected)
        .filter((came) => /^(progress|answered)\t/.test(came));
      const actual = Array.of<string>();
      const engine = new Engine(standIn("replay", name));
      try {
        for (const said of scripted.said) {
          if (said.command !== "do" || !said.rest.startsWith("ask\t")) continue;
          const { game, ask } = sessionTest.asking({ ChessDown }, said.rest);
          const answered = await engine.ask(game, ask, (progress) => {
            actual.push(sessionTest.output({ type: "progress", ...progress }));
          });
          assert.ok(answered != null);
          actual.push(sessionTest.output({ type: "answered", ...answered }));
        }
      } finally {
        engine.close();
      }
      assert.ok(expected.length > 20);
      assert.deepEqual(actual, expected);
    });
  }

  it("should say who the engine is and what it can be set to", {}, async () => {
    const engine = new Engine(standIn("waits"));
    try {
      // Until it has said, nothing is known to fit it.
      assert.deepEqual(engine.fitOptions({}), {
        type: "notOffered",
        option: "UCI_Chess960"
      });
      const named = await engine.ready();
      // Asked again, it is the same.
      assert.deepEqual(await engine.ready(), named);
      assert.equal(named.name, "Stockfish 19 WASM");
      assert.equal(named.options.length, 13);
      assert.equal(engine.fitOptions({ wdl: true }), null);
      assert.deepEqual(engine.fitOptions({ threads: 64 }), {
        type: "outOfRange",
        option: "Threads",
        value: 64,
        min: 1,
        max: 1
      });
    } finally {
      engine.close();
    }
  });

  it("should take a request back when its signal says so", {}, async () => {
    const engine = new Engine(standIn("waits"));
    try {
      const told = Promise.withResolvers<void>();
      const taken = new AbortController();
      // A search for a minute, which the stand-in never ends by itself.
      const asking = engine.ask(
        game(),
        { gameId: "one", limit: { moveTimeMs: 60_000 } },
        () => told.resolve(),
        taken.signal
      );
      await told.promise;
      taken.abort();
      const answered = await asking;
      assert.deepEqual(answered?.answer, { type: "cancelled" });
      // The search was stopped and waited out, and the engine answers the next request.
      const next = await engine.ask(game(), {
        gameId: "one",
        limit: { depth: 1 }
      });
      assert.ok(next?.answer.type === "found");
      assert.equal(next.answer.analysis.best?.san, "h4");
      // A request whose signal has already said so is never searched.
      const never = await engine.ask(
        game(),
        { gameId: "one", limit: { moveTimeMs: 60_000 } },
        undefined,
        AbortSignal.abort()
      );
      assert.deepEqual(never?.answer, { type: "cancelled" });
    } finally {
      engine.close();
    }
  });

  it(
    "should refuse what a caller got wrong, where it was passed",
    {},
    async () => {
      const engine = new Engine(standIn("waits"));
      try {
        assert.throws(() => engine.ask(game(), { gameId: "one", limit: {} }), {
          code: "InvalidArg"
        });
        // A position the game does not have is no request.
        assert.equal(
          await engine.ask(game(), {
            gameId: "one",
            ply: 9,
            limit: { depth: 1 }
          }),
          null
        );
      } finally {
        engine.close();
      }
    }
  );

  it("should fail what waits when the engine ends", {}, async () => {
    const engine = new Engine(standIn("dies"));
    try {
      const answered = await engine.ask(game(), {
        gameId: "one",
        limit: { depth: 6 }
      });
      assert.deepEqual(answered?.answer, {
        type: "failed",
        failure: { type: "gone", reason: "the engine ended with code 7" },
        message: "the engine is gone: the engine ended with code 7"
      });
      // And what is asked after, for the same reason.
      const after = await engine.ask(game(), {
        gameId: "one",
        limit: { depth: 6 }
      });
      assert.deepEqual(after?.answer, answered.answer);
    } finally {
      engine.close();
    }
  });

  it("should say so when there is no such program", {}, async () => {
    const engine = new Engine({ command: "/no/such/engine" });
    await assert.rejects(engine.ready(), /the engine could not be started/);
    const answered = await engine.ask(game(), {
      gameId: "one",
      limit: { depth: 6 }
    });
    assert.ok(answered?.answer.type === "failed");
    assert.match(answered.answer.message, /the engine could not be started/);
    engine.close();
  });

  it(
    "should not wait for ever on an engine that says nothing",
    {},
    async () => {
      // One that never says who it is.
      const mute = new Engine({ ...standIn("silent"), greetingTimeoutMs: 100 });
      await assert.rejects(
        mute.ready(),
        /the engine did not say who it is within 100 ms/
      );
      mute.close();
      // And one that stops writing with an answer owed.
      const stalled = new Engine({
        ...standIn("waits"),
        silenceTimeoutMs: 150
      });
      try {
        const answered = await stalled.ask(game(), {
          gameId: "one",
          limit: { moveTimeMs: 60_000 }
        });
        assert.ok(answered?.answer.type === "failed");
        assert.deepEqual(answered.answer.failure, {
          type: "gone",
          reason: "the engine wrote nothing for 150 ms"
        });
      } finally {
        stalled.close();
      }
      // An engine nothing is owed by may be as quiet as it likes, for as long as it likes.
      // It is given a second to answer each line once it is asked, which the slowest
      // runner manages, and is left alone for longer than that first.
      const idle = new Engine({ ...standIn("waits"), silenceTimeoutMs: 1000 });
      try {
        await idle.ready();
        await new Promise((resolve) => setTimeout(resolve, 1500));
        const answered = await idle.ask(game(), {
          gameId: "one",
          limit: { depth: 1 }
        });
        assert.equal(answered?.answer.type, "found");
      } finally {
        idle.close();
      }
    }
  );

  it(
    "should end the engine when it is closed, and say so after",
    {},
    async () => {
      const engine = new Engine(standIn("waits"));
      await engine.ready();
      const waiting = engine.ask(game(), {
        gameId: "one",
        limit: { moveTimeMs: 60_000 }
      });
      engine.close();
      const closed = {
        type: "failed",
        failure: { type: "gone", reason: "the engine was closed" },
        message: "the engine is gone: the engine was closed"
      };
      assert.deepEqual((await waiting)?.answer, closed);
      const after = await engine.ask(game(), {
        gameId: "one",
        limit: { depth: 1 }
      });
      assert.deepEqual(after?.answer, closed);
      // Closed twice, it is closed.
      engine.close();
    }
  );

  it("should find the engine to run where the host says it is", {}, () => {
    // A file of JavaScript, which is how Stockfish built as WebAssembly comes, is run
    // with this Node.
    for (const file of [
      "/opt/stockfish/stockfish-19-single.js",
      "./engine.mjs",
      "engine.cjs"
    ]) {
      assert.deepEqual(Engine.command(file), {
        command: process.execPath,
        args: [file]
      });
    }
    assert.deepEqual(Engine.command("/usr/local/bin/stockfish"), {
      command: "/usr/local/bin/stockfish",
      args: []
    });
    // With nothing said, the one the environment names, and failing that the one the path
    // finds.
    const named = process.env.CHESSDOWN_ENGINE;
    try {
      process.env.CHESSDOWN_ENGINE = "/opt/an-engine";
      assert.deepEqual(Engine.command(), {
        command: "/opt/an-engine",
        args: []
      });
      delete process.env.CHESSDOWN_ENGINE;
      assert.deepEqual(Engine.command(), { command: "stockfish", args: [] });
      assert.deepEqual(Engine.command(""), { command: "stockfish", args: [] });
    } finally {
      if (named !== undefined) process.env.CHESSDOWN_ENGINE = named;
    }
  });
});
