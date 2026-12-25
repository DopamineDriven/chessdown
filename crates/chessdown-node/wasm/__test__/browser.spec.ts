import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { basename, dirname, extname, join } from "node:path";
import { after, before, describe, it } from "node:test";
import {
  ChessDown,
  Session,
  perft,
  scharnaglOf,
  startFen
} from "@d0paminedriven/chessdown-wasm/threadless";
import { chromium } from "playwright-core";
import { ChessTest } from "@/__test__/chess-test.ts";
import { SessionTest } from "@/__test__/session-test.ts";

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

const sessionTest = new SessionTest();

/** The recorded conversations a page has again, each asked one request at a time. */
const conversations = sessionTest.sessions.filter(
  ({ name }) => name === "a-session" || name === "a-session-with-several-limits"
);

/** What the page is given of each: its name, and what each of its requests asks. */
const asks = conversations.map(({ name, said }) => ({
  name,
  asks: said
    .filter(({ command, rest }) => command === "do" && rest.startsWith("ask\t"))
    .map(({ rest }) => sessionTest.scriptedAsk(rest))
}));

/**
 * A stand-in for an engine on a page: a worker that is talked to in lines, a line a
 * message, as Stockfish built for the web is. Everything it writes was written by
 * Stockfish once, in the recorded conversations. Asked to `replay` one, it has it again,
 * and fails if it is sent a line the recording does not have next. Otherwise it greets as
 * Stockfish does and searches until it is told to stop, a search to a depth apart, or says
 * nothing at all when it is `silent`.
 */
const standIn = `
const how = new URLSearchParams(self.location.search);
const recorded = ${JSON.stringify(
  Object.fromEntries(
    ["handshake", ...conversations.map(({ name }) => name)].map((name) => [
      name,
      sessionTest.recorded(name)
    ])
  )
)};
const greeting = recorded.handshake.filter(([mark]) => mark === "<").map(([, text]) => text);
greeting.length = greeting.indexOf("uciok") + 1;
const replayed = recorded[how.get("replay")];
if (replayed) {
  const sent = [];
  let at = 0;
  const go = () => {
    for (; at < replayed.length; at += 1) {
      const [mark, text] = replayed[at];
      if (mark === "<") postMessage(text);
      if (mark !== ">") continue;
      if (sent.length === 0) return;
      const got = sent.shift();
      if (got !== text) throw new Error("sent " + JSON.stringify(got) + " where the recording has " + JSON.stringify(text));
    }
  };
  onmessage = ({ data }) => { sent.push(data); go(); };
  go();
} else {
  onmessage = ({ data: line }) => {
    if (how.has("silent")) return;
    // All of the greeting in one message, a line under a line: a worker may send it so.
    if (line === "uci") postMessage(greeting.join("\\n"));
    else if (line === "isready") postMessage("readyok");
    else if (line.startsWith("go ")) {
      postMessage("info depth 1 seldepth 2 multipv 1 score cp 79 nodes 22 nps 11000 hashfull 0 time 2 pv h2h4");
      if (line.includes(" depth ")) postMessage("bestmove h2h4 ponder h7h5");
    } else if (line === "stop") postMessage("bestmove h2h4 ponder h7h5");
  };
}
`;

/**
 * What holds an engine on a page, written here as a page would write it: the package has
 * the conversation, in \`chess.session\`, and holding the engine's worker is the page's
 * own to do. Each line the engine writes is handed to the conversation, and what comes of
 * it is done: a line is sent, and a caller is told.
 */
const pipe = `
function hold(chess, url) {
  const worker = new Worker(url);
  const waiting = new Map();
  const named = Promise.withResolvers();
  let gone = false;
  const run = (outputs) => {
    for (const output of outputs) {
      if (output.type === "send") worker.postMessage(output.line);
      else if (output.type === "named") named.resolve(output);
      else if (output.type === "progress") waiting.get(output.request)?.onProgress?.(output);
      else {
        waiting.get(output.request)?.resolve(output);
        waiting.delete(output.request);
      }
    }
  };
  // What is told to the conversation is answered in the order it was told.
  const follow = (coming) => coming.then(run);
  const lose = (reason) => {
    if (gone) return;
    gone = true;
    worker.terminate();
    follow(chess.session.gone(reason));
  };
  worker.onmessage = ({ data }) => {
    if (!gone) for (const line of data.split("\\n")) follow(chess.session.read(line));
  };
  worker.onerror = (event) => lose("the engine's worker failed: " + event.message);
  follow(chess.session.start());
  return {
    ready: named.promise,
    async ask(ask, { onProgress, signal } = {}) {
      const accepted = await chess.session.ask(ask);
      if (accepted === null) return null;
      const answered = Promise.withResolvers();
      waiting.set(accepted.request, { resolve: answered.resolve, onProgress });
      const cancel = () => follow(chess.session.cancel(accepted.request));
      signal?.addEventListener("abort", cancel, { once: true });
      run(accepted.outputs);
      if (signal?.aborted) cancel();
      return answered.promise;
    },
    close: () => lose("the engine was closed")
  };
}
`;

/** A third page: an engine, held by the page and asked about the worker's game. */
const engineScenario = `
import { ChessWorker } from "./client.js";
${pipe}
const out = {};
try {
  const chess = new ChessWorker();
  await chess.ready;
  // Each recorded conversation again, with an engine begun for it.
  out.conversations = {};
  for (const { name, asks } of ${JSON.stringify(asks)}) {
    const engine = hold(chess, "/stand-in.js?replay=" + name);
    const told = [];
    const names = {};
    let game = null;
    for (const { gameId, fen, moves, ask } of asks) {
      // A game goes on under its name, and another name begins another.
      if (game === null || game.name !== gameId) {
        await chess.fromFen(fen);
        game = { name: gameId, played: 0 };
      }
      for (const move of moves.slice(game.played)) await chess.play(move);
      game.played = moves.length;
      names[(await chess.snapshot()).gameId] = gameId;
      told.push(await engine.ask(ask, { onProgress: (progress) => told.push(progress) }));
    }
    out.conversations[name] = { told, names, named: await engine.ready };
    engine.close();
  }
  // A request taken back while it is searched, and the engine asked again.
  await chess.fromFen("rnqbbnkr/pppppppp/8/8/8/8/PPPPPPPP/RNQBBNKR w HAha - 0 1");
  await chess.play("f1g3");
  await chess.play("f8g6");
  const waits = hold(chess, "/stand-in.js?waits");
  out.unnamed = await chess.session.fitOptions({});
  const taken = new AbortController();
  const cancelled = await waits.ask(
    { limit: { moveTimeMs: 60000 } },
    { signal: taken.signal, onProgress: () => taken.abort() }
  );
  out.cancelled = cancelled.answer;
  // A request whose signal had already said so is never searched.
  out.never = (await waits.ask({ limit: { moveTimeMs: 60000 } }, { signal: AbortSignal.abort() })).answer;
  const next = await waits.ask({ limit: { depth: 1 } });
  out.next = [next.answer.type, next.answer.analysis.best.san];
  out.fits = [await chess.session.fitOptions({}), await chess.session.fitOptions({ threads: 64 })];
  // What a caller got wrong, and a position the game does not have.
  out.wrong = await waits.ask({ limit: {} }).then(() => "answered", (error) => error.message);
  out.none = await waits.ask({ ply: 9, limit: { depth: 1 } });
  // An answer says which game it was asked about and how the game stood, as a snapshot
  // does, so the move found is played on that game in that state and on no other.
  const before = await chess.snapshot();
  out.about = [next.asked.gameId === before.gameId, next.asked.revision === before.revision, next.asked.fen === before.live.fen];
  out.played = (await chess.play(next.answer.analysis.best.uci, next.asked)).type;
  out.late = await chess.play("h7h5", next.asked);
  waits.close();
  out.closed = (await waits.ask({ limit: { depth: 1 } })).answer;
  // An engine that is sent a line it does not expect fails, and what waits fails with it.
  const refuses = hold(chess, "/stand-in.js?replay=handshake");
  out.failed = (await refuses.ask({ limit: { depth: 1 } })).answer;
  // The chess worker says when it has ended, and why. Nothing can be told to the
  // conversation after that.
  chess.terminate();
  out.closedWith = (await chess.closed).message;
  out.ended = await chess.session.fitOptions({}).then(() => "answered", (error) => error.message);
} catch (error) {
  document.body.dataset.error = String((error && error.stack) || error);
}
document.body.dataset.report = JSON.stringify(out);
`;

/**
 * A real engine on a page, where a host has one: the file of a worker that speaks UCI, such
 * as Stockfish built for the web, named by `CHESSDOWN_ENGINE_WORKER`. What stands beside it
 * is served with it. With nothing named, as on every runner that builds this package, no
 * engine is run and the test that asks one says so and passes.
 */
const liveWorker = process.env.CHESSDOWN_ENGINE_WORKER ?? "";

/** A fourth page: that engine, asked about a game that is not ordinary chess. */
const liveScenario = `
import { ChessWorker } from "./client.js";
${pipe}
const out = {};
try {
  const chess = new ChessWorker();
  const engine = hold(chess, "/live/${basename(liveWorker)}");
  const named = await engine.ready;
  out.name = named.name;
  out.chess960 = named.options.some((option) => option.name === "UCI_Chess960");
  await chess.start(425);
  await chess.play("f1g3");
  const game = (await chess.play("f8g6")).snapshot;
  let lines = 0;
  let whole = true;
  const answered = await engine.ask(
    { limit: { depth: 8 }, options: { wdl: true } },
    { onProgress: ({ analysis }) => { lines += 1; whole = whole && analysis.line.length === analysis.lineUci.length; } }
  );
  const { analysis } = answered.answer;
  out.found = [answered.answer.type, analysis.depth, analysis.bound, analysis.odds !== null];
  out.legal = game.live.legalMoves.some((move) => move.uci === analysis.best.uci);
  out.lines = [lines > 0, whole];
  out.about = [answered.asked.gameId === game.gameId, answered.asked.revision === game.revision, answered.asked.fen === game.live.fen];
  // A search that would run for a minute is taken back, and the engine goes on.
  const taken = new AbortController();
  const began = performance.now();
  const cancelled = await engine.ask({ limit: { moveTimeMs: 60000 } }, { signal: taken.signal, onProgress: () => taken.abort() });
  const next = await engine.ask({ limit: { depth: 4 } });
  out.taken = [cancelled.answer.type, next.answer.type, next.answer.analysis.depth, performance.now() - began < 20000];
  out.played = (await chess.play(next.answer.analysis.best.uci, next.asked)).type;
  engine.close();
  chess.terminate();
} catch (error) {
  document.body.dataset.error = String((error && error.stack) || error);
}
document.body.dataset.report = JSON.stringify(out);
`;

/** A value as a page reports it: through JSON, which is how it is read back here. */
function reported(value: unknown): unknown {
  return JSON.parse(JSON.stringify(value));
}

/**
 * What a page reported with every `gameId` it has put back to the name the recording has for
 * that game, so that it can be held against what the build gives when it is asked by that name.
 */
function renamed(value: unknown, names: Map<string, unknown>): unknown {
  if (Array.isArray(value)) {
    return value.map((inner: unknown) => renamed(inner, names));
  }
  if (typeof value !== "object" || value === null) return value;
  return Object.fromEntries(
    Object.entries(value).map(([key, inner]: [string, unknown]) =>
      key === "gameId" && typeof inner === "string"
        ? ([key, names.get(inner)] as const)
        : ([key, renamed(inner, names)] as const)
    )
  );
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
    ["/untyped", untypedScenario],
    ["/engine", engineScenario],
    ["/live", liveScenario]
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
    } else if (path.startsWith("/stand-in.js")) {
      send("text/javascript", standIn);
    } else if (path.startsWith("/live/") && liveWorker !== "") {
      // The engine's own files, from where the host keeps them.
      readFile(join(dirname(liveWorker), basename(path))).then(
        (body) =>
          send(types.get(extname(path)) ?? "application/octet-stream", body),
        () => {
          response.writeHead(404);
          response.end();
        }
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
  /** The same, of the page that holds an engine. */
  const engine = new Map<string, string>();
  /** The same, of the page that holds a real engine, where there is one. */
  const live = new Map<string, string>();
  /** What that page reported, read back. */
  const engineAnswers = () => {
    const read: unknown = JSON.parse(engine.get("report") ?? "{}");
    assert.ok(typeof read === "object" && read !== null);
    return new Map<string, unknown>(Object.entries(read));
  };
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
      await read("/engine", engine);
      if (liveWorker !== "") await read("/live", live);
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

  it(
    "should have each recorded conversation with an engine again, as the build has it in Node",
    {},
    () => {
      assert.equal(engine.get("error"), undefined);
      const reportedOf = engineAnswers().get("conversations");
      assert.ok(typeof reportedOf === "object" && reportedOf !== null);
      const byName = new Map<string, unknown>(Object.entries(reportedOf));
      assert.equal(conversations.length, 2);
      for (const scripted of conversations) {
        const had = byName.get(scripted.name);
        assert.ok(typeof had === "object" && had !== null, scripted.name);
        assert.ok("told" in had && "names" in had && "named" in had);
        // The page's names for its games, put back to the names the recording has. They
        // are told apart alike: a game that goes on keeps its name, and another has another.
        assert.ok(typeof had.names === "object" && had.names !== null);
        const names = new Map<string, unknown>(Object.entries(had.names));
        // Everything the build tells a caller in the conversation, in the order it does.
        const expected = sessionTest.callerHeard(
          { ChessDown, Session },
          scripted
        );
        assert.ok(expected.length > 20, scripted.name);
        assert.deepEqual(
          renamed(had.told, names),
          reported(expected),
          scripted.name
        );
        assert.partialDeepStrictEqual(had.named, {
          type: "named",
          name: "Stockfish 19 WASM"
        });
      }
    }
  );

  it(
    "should take a request back, say what an engine takes, and play its move where it was meant",
    {},
    () => {
      const got = engineAnswers();
      // Until the engine has said what it can be set to, nothing is known to fit it.
      assert.deepEqual(got.get("unnamed"), {
        type: "notOffered",
        option: "UCI_Chess960"
      });
      assert.deepEqual(got.get("cancelled"), { type: "cancelled" });
      assert.deepEqual(got.get("never"), { type: "cancelled" });
      assert.deepEqual(got.get("next"), ["found", "h4"]);
      assert.deepEqual(got.get("fits"), [
        null,
        { type: "outOfRange", option: "Threads", value: 64, min: 1, max: 1 }
      ]);
      assert.equal(got.get("none"), null);
      // The answer was about the worker's game as it stood, and its move landed on that
      // game in that state. A second move meant for the same state came late.
      assert.deepEqual(got.get("about"), [true, true, true]);
      assert.equal(got.get("played"), "played");
      assert.deepEqual(got.get("late"), { type: "rejected", reason: "stale" });
    }
  );

  it(
    "should answer that the engine is gone, and reject for what a caller got wrong",
    {},
    () => {
      const got = engineAnswers();
      const gone = (reason: string) => ({
        type: "failed",
        failure: { type: "gone", reason },
        message: `the engine is gone: ${reason}`
      });
      assert.match(
        String(got.get("wrong")),
        /a depth, a count of nodes or a time/
      );
      assert.deepEqual(got.get("closed"), gone("the engine was closed"));
      // The stand-in was sent a line its recording did not have next, and said so.
      assert.partialDeepStrictEqual(got.get("failed"), {
        type: "failed",
        failure: { type: "gone" }
      });
      assert.match(
        JSON.stringify(got.get("failed")),
        /the engine's worker failed: .*where the recording has/
      );
      // With the chess worker ended, it says so and why, and the conversation is refused.
      assert.equal(got.get("closedWith"), "the worker was ended");
      assert.equal(got.get("ended"), "the worker was ended");
    }
  );

  it(
    "should ask a real engine on a page, where a host has one",
    {
      skip:
        liveWorker === ""
          ? "no engine was named: set CHESSDOWN_ENGINE_WORKER to the file of a worker that speaks UCI"
          : false
    },
    () => {
      assert.equal(live.get("error"), undefined);
      const read: unknown = JSON.parse(live.get("report") ?? "{}");
      // What any strong engine does. No score and no chosen move is held: those are the
      // engine's own.
      assert.partialDeepStrictEqual(read, {
        chess960: true,
        found: ["found", 8, "exact", true],
        legal: true,
        lines: [true, true],
        about: [true, true, true],
        taken: ["cancelled", "found", 4, true],
        played: "played"
      });
      assert.ok(typeof read === "object" && read !== null && "name" in read);
      assert.ok(typeof read.name === "string" && read.name.length > 0);
    }
  );
});
