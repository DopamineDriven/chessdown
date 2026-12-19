import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join } from "node:path";
import { after, before, describe, it } from "node:test";
import {
  ChessDown,
  perft,
  scharnaglOf,
  startFen
} from "@d0paminedriven/chessdown-wasm/threadless";
import { chromium } from "playwright-core";
import { ChessTest } from "@/__test__/chess-test.ts";

/**
 * The worker entry, on a real page.
 *
 * The package's `dist` folder is served as it ships, with no header that
 * isolates the page, and the Chrome on this machine loads a page that starts
 * the worker and plays every scripted game through it, by the names the
 * build itself gives its verbs. The page writes what it got where this can
 * read it, and the answers are held against what the same build gives in
 * Node, which the suite beside this holds to the core's fixtures.
 */
const chessTest = new ChessTest();
const games = chessTest.games;

/** What the page is given of each scripted game: its name, and what each line says to do. */
const scripts = games.map(({ name, steps }) => ({
  name,
  steps: steps.map(({ command, argument }) => [command, argument])
}));

const types = new Map<string, string>([
  [".js", "text/javascript"],
  [".wasm", "application/wasm"]
]);

/** How many times the page asks for a deep count at once. */
const AT_ONCE = 6;

/** What the page does, and reports as JSON on its body. */
const scenario = `
import { ChessWorker } from "./client.js";
const out = {};
try {
  const chess = new ChessWorker();
  // Asked at once, before the worker has loaded anything.
  const early = chess.startFen(518);
  out.early = await Promise.race([early, new Promise((settle) => setTimeout(() => settle("never answered"), 5000))]);
  out.target = await chess.ready;
  // A game's verb asked before any game has begun.
  document.body.dataset.noGame = await chess.snapshot().then(() => "answered", (error) => error.message);
  // Every scripted game: what each line's verb answers, and the game as it then stands.
  out.games = {};
  out.pgn = [];
  for (const { name, steps } of ${JSON.stringify(scripts)}) {
    const told = [];
    for (const [command, argument] of steps) {
      const answer =
        command === "start" ? await chess.start(Number.parseInt(argument, 10))
        : command === "fen" ? await chess.fromFen(argument)
        : command === "play" ? await chess.play(argument)
        : command === "undo" ? await chess.undo()
        : command === "redo" ? await chess.redo()
        : await chess.inspect(Number.parseInt(argument, 10));
      told.push({ answer, after: await chess.snapshot() });
    }
    out.games[name] = told;
    out.pgn.push(await chess.pgn([{ name: "Event", value: name }]));
  }
  // A move meant for one state of one game is played on that state of that game alone.
  const first = await chess.start(518);
  const moved = await chess.play("e2e4", first);
  out.meant = moved.type;
  // The reply is decided on the snapshot that move gave, and is played on it.
  out.reply = (await chess.play("e7e5", moved.snapshot)).type;
  // The game has moved on, and a move decided on a state it has left is late.
  out.late = await chess.play("g1f3", first);
  // A new game takes the worker. The old game's reply does not land on it.
  const second = await chess.start(518);
  out.ids = [typeof first.gameId, first.gameId.length > 0, first.gameId !== second.gameId];
  out.other = await chess.play("e2e4", { gameId: first.gameId, revision: second.revision });
  out.untouched = (await chess.snapshot()).revision;
  // A move that says nothing of what it is meant for is played on the game there is.
  out.unmarked = (await chess.play("e2e4")).type;
  // What needs no game, and what is asked of the game without changing it.
  out.tables = {
    startFen: await chess.startFen(959),
    scharnaglOf: await chess.scharnaglOf(await chess.startFen(425)),
    none: await chess.scharnaglOf("4k3/8/8/8/8/8/8/4K2R w H - 0 1")
  };
  out.line = await chess.line(["e7e5", "g1f3"]);
  out.counts = [await chess.perft(3), await chess.perftAsync(3)];
  // Deep counts, asked for together, while a timer on the page keeps time.
  let ticks = 0;
  const timer = setInterval(() => { ticks += 1; }, 5);
  const started = performance.now();
  await chess.start(518);
  out.deep = await Promise.all(Array.from({ length: ${AT_ONCE} }, () => chess.perftAsync(5)));
  clearInterval(timer);
  document.body.dataset.ms = String(Math.round(performance.now() - started));
  document.body.dataset.ticks = String(ticks);
  document.body.dataset.rejected = await chess.start(960).then(() => "answered", (error) => error.message);
  // A game that could not be begun leaves the one that was there.
  out.kept = (await chess.snapshot()).startId;
  chess.terminate();
  document.body.dataset.ended = await chess.snapshot().then(() => "answered", (error) => error.message);
  out.isolated = globalThis.crossOriginIsolated;
} catch (error) {
  document.body.dataset.error = String((error && error.stack) || error);
}
document.body.dataset.report = JSON.stringify(out);
`;

/**
 * A second page, served by a server that does not call a `.wasm` file what it
 * is, as a plain file server or a store of files often does not.
 */
const untypedScenario = `
import { ChessWorker } from "./client.js";
try {
  const chess = new ChessWorker();
  await chess.ready;
  await chess.fromFen("4k3/8/8/8/8/8/8/6KR w H - 0 1");
  const played = await chess.play("g1h1");
  document.body.dataset.san = played.type === "played" ? played.snapshot.live.lastMove.san : played.reason;
} catch (error) {
  document.body.dataset.error = String((error && error.message) || error);
}
document.body.dataset.report = "done";
`;

/** A value as a page reports it: through JSON, which is how it is read back here. */
function reported(value: unknown): unknown {
  return JSON.parse(JSON.stringify(value));
}

/**
 * What a page reported with every `gameId` taken off it, so that it can be held against what
 * the build gives, which knows of no such thing. Each one taken off is added to `ids`.
 */
function unmarked(value: unknown, ids: unknown[]): unknown {
  if (Array.isArray(value)) {
    return value.map((inner: unknown) => unmarked(inner, ids));
  }
  if (typeof value !== "object" || value === null) return value;
  return Object.fromEntries(
    Object.entries(value).flatMap(([key, inner]: [string, unknown]) => {
      if (key !== "gameId") return [[key, unmarked(inner, ids)] as const];
      ids.push(inner);
      return [];
    })
  );
}

/** How many snapshots of a game there are in what a build answered. */
function snapshots(value: unknown): number {
  if (Array.isArray(value)) {
    return value.reduce(
      (sum: number, inner: unknown) => sum + snapshots(inner),
      0
    );
  }
  if (typeof value !== "object" || value === null) return 0;
  const own = "revision" in value && "live" in value ? 1 : 0;
  return Object.values(value).reduce(
    (sum: number, inner: unknown) => sum + snapshots(inner),
    own
  );
}

describe("the worker entry on a page", () => {
  const pages = new Map<string, string>([
    ["/", scenario],
    ["/untyped", untypedScenario]
  ]);
  /** Whether the server says what kind of file it sends. It stops for the second page. */
  let typed = true;
  const server = createServer((request, response) => {
    const path = request.url ?? "/";
    const send = (type: string, body: Buffer | string) => {
      response.writeHead(200, { "content-type": type });
      response.end(body);
    };
    const scripted = pages.get(path);
    if (scripted) {
      send(
        "text/html",
        `<!doctype html><body><script type="module">${scripted}</script></body>`
      );
    } else {
      readFile(join("wasm/dist", path)).then(
        (body) =>
          send(
            // Only the `.wasm` goes untyped: a page will not run a script sent as anything else.
            (extname(path) === ".wasm" && !typed
              ? undefined
              : types.get(extname(path))) ?? "application/octet-stream",
            body
          ),
        () => {
          response.writeHead(404);
          response.end();
        }
      );
    }
  });
  /** What the page wrote on its body: the answers as JSON, and the rest a string each. */
  const page = new Map<string, string>();
  /** The same, of the page served with no type on its `.wasm` file. */
  const untyped = new Map<string, string>();
  /** The answers, read back. */
  const answers = () => {
    const read: unknown = JSON.parse(page.get("report") ?? "{}");
    assert.ok(typeof read === "object" && read !== null);
    return new Map<string, unknown>(Object.entries(read));
  };

  before(async () => {
    await new Promise<void>((listening) =>
      server.listen(0, "127.0.0.1", listening)
    );
    const address = server.address();
    assert.ok(typeof address === "object" && address !== null);
    const browser = await chromium.launch({
      channel: "chrome",
      args: ["--no-sandbox"]
    });
    try {
      const read = async (path: string, into: Map<string, string>) => {
        const tab = await browser.newPage();
        await tab.goto(`http://127.0.0.1:${address.port}${path}`);
        await tab.waitForFunction(
          () => document.body.dataset.report !== undefined,
          undefined,
          { timeout: 60_000 }
        );
        const written = await tab.evaluate(() =>
          Object.entries(document.body.dataset)
        );
        for (const [name, value] of written) into.set(name, value ?? "");
      };
      await read("/", page);
      typed = false;
      await read("/untyped", untyped);
    } finally {
      await browser.close();
    }
  });
  after(() => server.close());

  it(
    "should start on a page that is not isolated, and answer a call made before it had",
    {},
    () => {
      assert.equal(page.get("error"), undefined);
      const got = answers();
      assert.equal(got.get("early"), startFen(518));
      assert.equal(got.get("target"), "wasm32-wasip1");
      assert.equal(got.get("isolated"), false);
    }
  );

  it(
    "should come to what the build answers in Node, at every line of every scripted game",
    {},
    () => {
      const told = answers().get("games");
      assert.ok(typeof told === "object" && told !== null);
      const byName = new Map<string, unknown>(Object.entries(told));
      assert.equal(byName.size, games.length);
      for (const scripted of games) {
        const ids = Array.of<unknown>();
        const expected = reported(chessTest.asked(ChessDown, scripted));
        assert.deepEqual(
          unmarked(byName.get(scripted.name), ids),
          expected,
          scripted.name
        );
        // Every snapshot the worker gave says which game it is of, and it is one game
        // throughout, under a name that is some text.
        assert.equal(ids.length, snapshots(expected), scripted.name);
        assert.equal(new Set(ids).size, 1, scripted.name);
        assert.ok(ids.every((id) => typeof id === "string" && id !== ""));
      }
    }
  );

  it("should write the games out as the core writes them", {}, () => {
    const written = answers().get("pgn");
    assert.ok(Array.isArray(written));
    assert.equal(written.join("\n"), chessTest.pgn);
  });

  it(
    "should play a move only on the game and the state it was meant for",
    {},
    () => {
      const got = answers();
      const stale = { type: "rejected", reason: "stale" };
      assert.equal(got.get("meant"), "played");
      assert.equal(got.get("reply"), "played");
      assert.deepEqual(got.get("late"), stale);
      // Each game has a name of its own, and the old game's reply did not land on the new one.
      assert.deepEqual(got.get("ids"), ["string", true, true]);
      assert.deepEqual(got.get("other"), stale);
      assert.equal(got.get("untouched"), 0);
      assert.equal(got.get("unmarked"), "played");
    }
  );

  it(
    "should answer what needs no game, and tell a line and count from where the game stands",
    {},
    () => {
      const got = answers();
      assert.deepEqual(got.get("tables"), {
        startFen: startFen(959),
        scharnaglOf: scharnaglOf(startFen(425)),
        none: null
      });
      // The game on the page stood after 1. e4, as this one does.
      const game = ChessDown.start(518);
      assert.equal(game.play("e2e4").type, "played");
      assert.deepEqual(got.get("line"), reported(game.line(["e7e5", "g1f3"])));
      assert.deepEqual(got.get("counts"), [game.perft(3), game.perft(3)]);
    }
  );

  it("should leave the page free while it works", {}, (test) => {
    // A timer on the page is asked to fire every 5 ms while the worker counts five moves
    // deep, several times over. On the page's own thread it would not fire until the end.
    const ms = Number.parseInt(page.get("ms") ?? "0", 10);
    const ticks = Number.parseInt(page.get("ticks") ?? "0", 10);
    test.diagnostic(`the page's timer fired ${ticks} times in ${ms} ms`);
    assert.ok(ms > 50, `the counting took ${ms} ms, too short to tell`);
    assert.ok(ticks >= ms / 50, `${ticks} ticks in ${ms} ms`);
    // Each asking was answered, with the count everyone has for ordinary chess.
    assert.deepEqual(
      answers().get("deep"),
      Array.from({ length: AT_ONCE }, () => perft(startFen(518), 5))
    );
    assert.equal(perft(startFen(518), 5), 4_865_609);
  });

  it(
    "should reject for what a caller got wrong, and for anything asked after it is ended",
    {},
    () => {
      assert.match(page.get("noGame") ?? "", /^no game has begun/);
      assert.match(page.get("rejected") ?? "", /a whole number from 0 to 959/);
      assert.equal(answers().get("kept"), 518);
      assert.equal(page.get("ended"), "the worker was ended");
    }
  );

  it(
    "should start from a server that does not say its file is WebAssembly",
    {},
    () => {
      // A browser will only compile a `.wasm` as it arrives when the server calls it
      // `application/wasm`. From any other the worker takes the whole file first.
      assert.equal(untyped.get("error"), undefined);
      assert.equal(untyped.get("san"), "O-O");
    }
  );
});
