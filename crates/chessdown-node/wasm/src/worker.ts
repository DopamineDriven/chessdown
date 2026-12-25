/**
 * Runs in a worker: loads the build without threads, holds one game, and
 * answers one call at a time. Everything it needs is bundled into this one
 * file, and the `.wasm` sits beside it, so the two can be served from
 * anywhere together.
 *
 * It also holds one conversation with an engine, beside the game the engine
 * is asked about. It holds no engine: the page does, and tells this what
 * the engine wrote.
 */
import { instantiate } from "@d0paminedriven/chessdown-wasm/workerd";
import type { Wire } from "./protocol.ts";
// The bundler puts the build beside this file and says where.
import wasmUrl from "../chessdown-node-wasm.wasm32-wasip1.wasm?url";

/** The build, started. */
type Build = Awaited<ReturnType<typeof instantiate>>;

type Game = InstanceType<Build["ChessDown"]>;

/**
 * The game the worker holds: the page's name for it, and how many times it
 * has changed, which is kept from the snapshots the game gives.
 */
interface Held {
  game: Game;
  gameId: string;
  revision: number;
}

/** The one game. Beginning another puts it in this one's place. */
let held: Held | undefined;

/** The one conversation with an engine. It begins when it is first told anything. */
let session: InstanceType<Build["Session"]> | undefined;

/** Says a thing to the page, checked against what the page expects to hear. */
function tell(said: Wire.WorkerToPage) {
  globalThis.postMessage(said);
}

function message(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

/**
 * The build, compiled. A browser compiles a `.wasm` as it arrives only when the
 * server calls it `application/wasm`; from a server that does not, the whole
 * file is taken first and compiled then.
 */
async function compiled() {
  const response = await fetch(wasmUrl);
  if (!response.ok) {
    throw new Error(
      `the build was not found beside the worker (${response.status} for ${wasmUrl})`
    );
  }
  const type = response.headers.get("content-type") ?? "";
  return type.startsWith("application/wasm")
    ? WebAssembly.compileStreaming(response)
    : WebAssembly.compile(await response.arrayBuffer());
}

/**
 * The build, compiled and started, with the page told which it is; or nothing,
 * with the page told why.
 */
async function start() {
  try {
    const build = await instantiate(await compiled());
    tell({ type: "ready", target: build.__napiBindingTarget });
    return build;
  } catch (error) {
    tell({ type: "broken", message: message(error) });
    return undefined;
  }
}

/** The game there is. A verb of a game asked before one has begun is the caller's mistake. */
function playing() {
  if (!held) {
    throw new Error("no game has begun: begin one with start or fromFen");
  }
  return held;
}

/**
 * A snapshot with the name of its game on it. The worker's count of the
 * game's changes is brought up to the snapshot's as it goes by.
 */
function named(of: Held, snapshot: ReturnType<Game["snapshot"]>) {
  of.revision = snapshot.revision;
  return { ...snapshot, gameId: of.gameId };
}

/**
 * Takes a game in the place of the one held, under the name the page gave
 * it, and gives its first snapshot. A game that could not be begun never
 * gets here, so the one held stays.
 */
function begin(game: Game, gameId: string) {
  held = { game, gameId, revision: 0 };
  return named(held, game.snapshot());
}

function answer(build: Build, call: Wire.PageToWorker.Call) {
  const { id } = call;
  switch (call.verb) {
    case "start":
      return {
        type: "answer",
        id,
        verb: call.verb,
        value: begin(build.ChessDown.start(...call.args), call.gameId)
      } as const;
    case "fromFen":
      return {
        type: "answer",
        id,
        verb: call.verb,
        value: begin(build.ChessDown.fromFen(...call.args), call.gameId)
      } as const;
    case "startFen":
      return {
        type: "answer",
        id,
        verb: call.verb,
        value: build.ChessDown.startFen(...call.args)
      } as const;
    case "scharnaglOf":
      return {
        type: "answer",
        id,
        verb: call.verb,
        value: build.ChessDown.scharnaglOf(...call.args)
      } as const;
    case "play": {
      const here = playing();
      const [uci, meant] = call.args;
      // A move that says what it is meant for is played on that game in that state, and on
      // no other: the game may have been begun again, or have moved on, since it was sent.
      if (
        meant !== undefined &&
        (meant.gameId !== here.gameId || meant.revision !== here.revision)
      ) {
        return {
          type: "answer",
          id,
          verb: call.verb,
          value: { type: "rejected", reason: "stale" }
        } as const;
      }
      const played = here.game.play(uci);
      if (played.type === "played") {
        return {
          type: "answer",
          id,
          verb: call.verb,
          value: { type: "played", snapshot: named(here, played.snapshot) }
        } as const;
      }
      return { type: "answer", id, verb: call.verb, value: played } as const;
    }
    case "undo": {
      const here = playing();
      return {
        type: "answer",
        id,
        verb: call.verb,
        value: named(here, here.game.undo())
      } as const;
    }
    case "redo": {
      const here = playing();
      return {
        type: "answer",
        id,
        verb: call.verb,
        value: named(here, here.game.redo())
      } as const;
    }
    case "snapshot": {
      const here = playing();
      return {
        type: "answer",
        id,
        verb: call.verb,
        value: named(here, here.game.snapshot())
      } as const;
    }
    case "inspect":
      return {
        type: "answer",
        id,
        verb: call.verb,
        value: playing().game.inspect(...call.args)
      } as const;
    case "pgn":
      return {
        type: "answer",
        id,
        verb: call.verb,
        value: playing().game.pgn(...call.args)
      } as const;
    case "line":
      return {
        type: "answer",
        id,
        verb: call.verb,
        value: playing().game.line(...call.args)
      } as const;
    case "perft":
      return {
        type: "answer",
        id,
        verb: call.verb,
        value: playing().game.perft(...call.args)
      } as const;
  }
}

/**
 * Tells the conversation with an engine one thing that happened, and gives
 * what came of it. What is asked is asked about the game the worker holds,
 * under the name the page gave it.
 */
function came(build: Build, told: Wire.PageToWorker.Told) {
  const { id } = told;
  // An engine that is started is a new engine, and what was said to the one before it is
  // no part of what is said to this one.
  if (told.verb === "start") {
    session = new build.Session();
    return {
      type: "came",
      id,
      verb: told.verb,
      value: session.start()
    } as const;
  }
  session ??= new build.Session();
  switch (told.verb) {
    case "ask": {
      const here = playing();
      const [ask] = told.args;
      return {
        type: "came",
        id,
        verb: told.verb,
        value: session.ask(here.game, { ...ask, gameId: here.gameId })
      } as const;
    }
    case "cancel":
      return {
        type: "came",
        id,
        verb: told.verb,
        value: session.cancel(...told.args)
      } as const;
    case "read":
      return {
        type: "came",
        id,
        verb: told.verb,
        value: session.read(...told.args)
      } as const;
    case "gone":
      return {
        type: "came",
        id,
        verb: told.verb,
        value: session.gone(...told.args)
      } as const;
    case "fitOptions":
      return {
        type: "came",
        id,
        verb: told.verb,
        value: session.fitOptions(...told.args)
      } as const;
  }
}

/** The build, started once. Every call waits on it. */
const starting = start();

// Listening begins here, before the build is loaded: a call that arrives while it loads
// is answered when it is ready, in the order the calls came, and is not lost.
globalThis.addEventListener(
  "message",
  ({ data }: MessageEvent<Wire.PageToWorker>) => {
    void starting.then((build) => {
      if (!build) {
        tell({
          type: "failed",
          id: data.id,
          message: "the build did not start"
        });
        return;
      }
      try {
        tell(data.type === "told" ? came(build, data) : answer(build, data));
      } catch (error) {
        tell({ type: "failed", id: data.id, message: message(error) });
      }
    });
  }
);
