import type {
  PageVerbs,
  Target,
  VerbArgs,
  VerbRT,
  Wire,
  WorkerKeys
} from "./protocol.ts";

export type {
  AsyncGameKeys,
  BeginKeys,
  ClassKeys,
  GameKeys,
  Meant,
  Named,
  PageKeys,
  PageVerbs,
  Snapshot,
  Stale,
  SyncGameKeys,
  TableKeys,
  Target,
  VerbArgs,
  VerbRT,
  Wire,
  WorkerKeys
} from "./protocol.ts";

/** The two ends of one call's promise. */
interface Settle<T> {
  resolve: (value: T) => void;
  reject: (reason: Error) => void;
}

/** The calls still waiting, by the verb the worker runs, so that an answer's verb says what it settles. */
type Waiting = {
  [K in WorkerKeys]: Map<number, Settle<VerbRT<K>>>;
};

/**
 * A game of Chess960 in a worker of its own: the build's verbs, each
 * answered by a promise, with the page left free.
 *
 * The worker holds one game. `start` and `fromFen` begin one, in the place
 * of whatever game was there, and every other verb of a game is asked of it.
 * Each game is given a name as it begins, and every snapshot says which
 * game it is of and which state of it, so that a move decided on one
 * snapshot can be played on that game in that state and on nothing else.
 *
 * The worker holds its own copy of the WebAssembly build and its memory.
 * `terminate()` ends it and gives all of that back, which is the only way
 * WebAssembly memory is ever given back; calls still waiting, and any made
 * after, are rejected.
 *
 * Its verbs are the build's own, by the same names and with the same
 * answers, so that code that awaits the build's answers runs on this.
 */
export class ChessWorker implements PageVerbs {
  /** Resolves with the build's name once the worker can answer; rejects if it cannot start. */
  public readonly ready: Promise<Target>;
  private readonly worker: Worker;
  private readonly waiting = {
    start: new Map<number, Settle<VerbRT<"start">>>(),
    fromFen: new Map<number, Settle<VerbRT<"fromFen">>>(),
    startFen: new Map<number, Settle<VerbRT<"startFen">>>(),
    scharnaglOf: new Map<number, Settle<VerbRT<"scharnaglOf">>>(),
    play: new Map<number, Settle<VerbRT<"play">>>(),
    undo: new Map<number, Settle<VerbRT<"undo">>>(),
    redo: new Map<number, Settle<VerbRT<"redo">>>(),
    snapshot: new Map<number, Settle<VerbRT<"snapshot">>>(),
    inspect: new Map<number, Settle<VerbRT<"inspect">>>(),
    pgn: new Map<number, Settle<VerbRT<"pgn">>>(),
    line: new Map<number, Settle<VerbRT<"line">>>(),
    perft: new Map<number, Settle<VerbRT<"perft">>>()
  } satisfies Waiting;
  /** What this page's names for its games begin with: 64 bits no other page will have drawn. */
  private readonly origin = Array.from(
    crypto.getRandomValues(new Uint32Array(2)),
    (part) => part.toString(36)
  ).join("");
  private games = 0;
  private next = 0;
  private ended: Error | undefined;

  /**
   * `url` is where the worker's file is served from. It is found beside this
   * one unless told otherwise; an app that copies it elsewhere says where.
   */
  constructor(url: string | URL = new URL("./worker.js", import.meta.url)) {
    const starting = Promise.withResolvers<Target>();
    this.ready = starting.promise;
    this.worker = new Worker(url, { type: "module" });
    this.worker.addEventListener(
      "message",
      ({ data }: MessageEvent<Wire.WorkerToPage>) => {
        switch (data.type) {
          case "ready":
            starting.resolve(data.target);
            break;
          case "broken":
            this.end(new Error(data.message));
            starting.reject(new Error(data.message));
            break;
          case "answer":
            this.settle(data);
            break;
          case "failed":
            this.fail(data.id, new Error(data.message));
            break;
        }
      }
    );
    this.worker.addEventListener("error", (event) => {
      const error = new Error(event.message || "the worker could not start");
      this.end(error);
      starting.reject(error);
    });
  }

  // Each asks the worker for the verb of the same name. The answers are named by the verb,
  // and not written out: written out, each is the whole shape of what the build gives.

  /**
   * Begins a game from one of the 960 starts, by its number, in the place of
   * the game the worker had. Gives the new game's first snapshot.
   */
  public start(...args: VerbArgs<"start">): Promise<VerbRT<"start">> {
    return this.ask(this.waiting.start, (id) => ({
      type: "call",
      id,
      verb: "start",
      args,
      gameId: this.name()
    }));
  }

  /** Begins a game from any position, in the place of the game the worker had. */
  public fromFen(...args: VerbArgs<"fromFen">): Promise<VerbRT<"fromFen">> {
    return this.ask(this.waiting.fromFen, (id) => ({
      type: "call",
      id,
      verb: "fromFen",
      args,
      gameId: this.name()
    }));
  }

  /**
   * Plays a move. With `meant` given, the move is played only if the worker's
   * game is that game in that state, and is answered `stale` and not played
   * otherwise. A snapshot says both, so the snapshot the move was decided on
   * can be given as it is: an opponent's reply that took a while to find
   * cannot land on a game that has moved on, or on the one begun after it.
   */
  public play(...[uci, meant]: VerbArgs<"play">): Promise<VerbRT<"play">> {
    return this.ask(this.waiting.play, (id) => ({
      type: "call",
      id,
      verb: "play",
      // Only what says which game and which state goes, and not the whole of a snapshot.
      args: meant
        ? [uci, { gameId: meant.gameId, revision: meant.revision }]
        : [uci]
    }));
  }

  public undo(...args: VerbArgs<"undo">): Promise<VerbRT<"undo">> {
    return this.ask(this.waiting.undo, (id) => ({
      type: "call",
      id,
      verb: "undo",
      args
    }));
  }

  public redo(...args: VerbArgs<"redo">): Promise<VerbRT<"redo">> {
    return this.ask(this.waiting.redo, (id) => ({
      type: "call",
      id,
      verb: "redo",
      args
    }));
  }

  public snapshot(...args: VerbArgs<"snapshot">): Promise<VerbRT<"snapshot">> {
    return this.ask(this.waiting.snapshot, (id) => ({
      type: "call",
      id,
      verb: "snapshot",
      args
    }));
  }

  public inspect(...args: VerbArgs<"inspect">): Promise<VerbRT<"inspect">> {
    return this.ask(this.waiting.inspect, (id) => ({
      type: "call",
      id,
      verb: "inspect",
      args
    }));
  }

  public pgn(...args: VerbArgs<"pgn">): Promise<VerbRT<"pgn">> {
    return this.ask(this.waiting.pgn, (id) => ({
      type: "call",
      id,
      verb: "pgn",
      args
    }));
  }

  public line(...args: VerbArgs<"line">): Promise<VerbRT<"line">> {
    return this.ask(this.waiting.line, (id) => ({
      type: "call",
      id,
      verb: "line",
      args
    }));
  }

  public perft(...args: VerbArgs<"perft">): Promise<VerbRT<"perft">> {
    return this.ask(this.waiting.perft, (id) => ({
      type: "call",
      id,
      verb: "perft",
      args
    }));
  }

  /**
   * The build's own promise verb. The worker is already off the page's
   * thread, so it is answered by the twin that counts at once.
   */
  public perftAsync(
    ...args: VerbArgs<"perftAsync">
  ): Promise<VerbRT<"perftAsync">> {
    return this.ask(this.waiting.perft, (id) => ({
      type: "call",
      id,
      verb: "perft",
      args
    }));
  }

  // These two are asked about no game. They are here so that a page that has the worker
  // needs no second copy of the build on its own thread to ask them.
  public startFen(...args: VerbArgs<"startFen">): Promise<VerbRT<"startFen">> {
    return this.ask(this.waiting.startFen, (id) => ({
      type: "call",
      id,
      verb: "startFen",
      args
    }));
  }

  public scharnaglOf(
    ...args: VerbArgs<"scharnaglOf">
  ): Promise<VerbRT<"scharnaglOf">> {
    return this.ask(this.waiting.scharnaglOf, (id) => ({
      type: "call",
      id,
      verb: "scharnaglOf",
      args
    }));
  }

  /** Ends the worker and gives back its memory. Calls still waiting are rejected. */
  public terminate() {
    this.worker.terminate();
    this.end(new Error("the worker was ended"));
  }

  /** A name for a game that is about to begin: one no game has had. */
  private name() {
    return `${this.origin}-${this.games++}`;
  }

  /** Sends one call, and gives the promise its answer settles. */
  private ask<T>(
    calls: Map<number, Settle<T>>,
    call: (id: number) => Wire.PageToWorker
  ) {
    const { promise, resolve, reject } = Promise.withResolvers<T>();
    if (this.ended) {
      reject(this.ended);
      return promise;
    }
    const id = this.next++;
    calls.set(id, { resolve, reject });
    this.worker.postMessage(call(id));
    return promise;
  }

  private settle(data: Wire.WorkerToPage.Answer) {
    switch (data.verb) {
      case "start":
        return this.take(this.waiting.start, data.id)?.resolve(data.value);
      case "fromFen":
        return this.take(this.waiting.fromFen, data.id)?.resolve(data.value);
      case "startFen":
        return this.take(this.waiting.startFen, data.id)?.resolve(data.value);
      case "scharnaglOf":
        return this.take(this.waiting.scharnaglOf, data.id)?.resolve(
          data.value
        );
      case "play":
        return this.take(this.waiting.play, data.id)?.resolve(data.value);
      case "undo":
        return this.take(this.waiting.undo, data.id)?.resolve(data.value);
      case "redo":
        return this.take(this.waiting.redo, data.id)?.resolve(data.value);
      case "snapshot":
        return this.take(this.waiting.snapshot, data.id)?.resolve(data.value);
      case "inspect":
        return this.take(this.waiting.inspect, data.id)?.resolve(data.value);
      case "pgn":
        return this.take(this.waiting.pgn, data.id)?.resolve(data.value);
      case "line":
        return this.take(this.waiting.line, data.id)?.resolve(data.value);
      case "perft":
        return this.take(this.waiting.perft, data.id)?.resolve(data.value);
    }
  }

  private take<T>(calls: Map<number, Settle<T>>, id: number) {
    const call = calls.get(id);
    calls.delete(id);
    return call;
  }

  private fail(id: number, error: Error) {
    for (const calls of Object.values(this.waiting)) {
      calls.get(id)?.reject(error);
      calls.delete(id);
    }
  }

  private end(error: Error) {
    this.ended = error;
    for (const calls of Object.values(this.waiting)) {
      for (const call of calls.values()) call.reject(error);
      calls.clear();
    }
  }
}
