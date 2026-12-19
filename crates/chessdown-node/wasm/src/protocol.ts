/** The build the worker runs: the one without threads, which a plain page can load. */
type Binding = typeof import("@d0paminedriven/chessdown-wasm/threadless");

type Rm<T, P extends keyof T = keyof T> = {
  [S in keyof T as Exclude<S, P>]: T[S];
};

/** The class of a game, as the build has it. The worker holds one game of it. */
type Class = Binding["ChessDown"];

/** A game: what the page's verbs are asked of. */
type Game = InstanceType<Class>;

/** What the class does with no game: all that is on it but the shape of a game. */
type ClassVerbs = Rm<Class, "prototype">;

export type ClassKeys = keyof ClassVerbs;

type BeginKeysWorkup<K extends ClassKeys> = K extends ClassKeys
  ? ReturnType<ClassVerbs[K]> extends Game
    ? K
    : never
  : never;

/** The verbs that begin a game: the ones on the class that give a game back. */
export type BeginKeys = BeginKeysWorkup<ClassKeys>;

/** The verbs that are asked about no game, and need none. */
export type TableKeys = Exclude<ClassKeys, BeginKeys>;

/** The verbs of a game. */
export type GameKeys = keyof Game;

type AsyncGameKeysWorkup<T> = T extends `${string}Async` ? T : never;

/** The verbs of a game that answer with a promise. */
export type AsyncGameKeys = AsyncGameKeysWorkup<GameKeys>;

/** The verbs of a game that answer at once. */
export type SyncGameKeys = Exclude<GameKeys, AsyncGameKeys>;

/**
 * The verbs the worker runs: the ones that begin a game, the ones that need
 * none, and each verb of a game that answers at once. A verb of a game that
 * answers with a promise is not among them: the worker is already off the
 * page's thread, so it runs the twin that answers at once.
 */
export type WorkerKeys = BeginKeys | TableKeys | SyncGameKeys;

/** The verbs a page has: the worker's, and each promise verb of a game. */
export type PageKeys = WorkerKeys | AsyncGameKeys;

/** The game as it stands, as the build gives it. */
type BuildSnapshot = ReturnType<Game["snapshot"]>;

/**
 * Which game a snapshot is of. The page names each game as it begins it, and
 * the worker keeps the name beside the game.
 */
export interface Named {
  gameId: string;
}

/** A snapshot as it reaches the page: the game as it stands, and which game it is. */
export type Snapshot = BuildSnapshot & Named;

/**
 * A value as it reaches the page. A snapshot crosses with the name of its
 * game, wherever in an answer it is.
 */
type OnThePage<T> = T extends BuildSnapshot
  ? T & Named
  : T extends readonly (infer U)[]
    ? OnThePage<U>[]
    : T extends object
      ? { [K in keyof T]: OnThePage<T[K]> }
      : T;

/**
 * What a move is meant for: a game, and a state of it. A snapshot says both,
 * so the snapshot a move was decided on can be given as it is.
 */
export type Meant = Pick<Snapshot, "gameId" | "revision">;

/**
 * The answer to a move meant for a game, or a state of one, that is not the
 * one the worker has. Nothing was played.
 */
export interface Stale {
  type: "rejected";
  reason: "stale";
}

/**
 * What a verb takes, as the page gives it. `play` takes one thing more than
 * the build's does: what the move is meant for, when the caller says.
 */
export type VerbArgs<K extends PageKeys> = K extends "play"
  ? [...Parameters<Game[K]>, meant?: Meant]
  : K extends GameKeys
    ? Parameters<Game[K]>
    : K extends ClassKeys
      ? Parameters<ClassVerbs[K]>
      : never;

/**
 * What a verb gives, as it reaches the page. A verb that begins a game gives
 * the game's first snapshot, since a game itself stays with the worker. For a
 * verb that gives a promise this is what the promise holds: `Awaited` leaves
 * anything else as it is, so a verb and its `Async` twin give the same.
 */
export type VerbRT<K extends PageKeys> = K extends BeginKeys
  ? Snapshot
  : K extends "play"
    ? OnThePage<ReturnType<Game[K]>> | Stale
    : K extends GameKeys
      ? OnThePage<Awaited<ReturnType<Game[K]>>>
      : K extends ClassKeys
        ? ReturnType<ClassVerbs[K]>
        : never;

/**
 * The build's own verbs, as a page has them: each answers with a promise.
 * The worker's client is one of these, so code that awaits the build's
 * answers runs on it.
 */
export type PageVerbs = {
  [K in PageKeys]: (...args: VerbArgs<K>) => Promise<VerbRT<K>>;
};

/** Which build answered. */
export type Target = Binding["__napiBindingTarget"];

export namespace Wire {
  export namespace PageToWorker {
    /**
     * One call for each verb the worker runs, so that the verb says what
     * `args` are. A call that begins a game carries the page's name for it.
     */
    export type Call = {
      [K in WorkerKeys]: {
        type: "call";
        /** Pairs the answer with the call: the worker gives it back unchanged. */
        id: number;
        verb: K;
        args: VerbArgs<K>;
      } & (K extends BeginKeys ? Named : unknown);
    }[WorkerKeys];
  }

  export namespace WorkerToPage {
    /** The build is loaded, and calls will be answered. */
    export interface Ready {
      type: "ready";
      target: Target;
    }
    /** The build did not load: no call will be answered. */
    export interface Broken {
      type: "broken";
      message: string;
    }
    /** One answer for each verb, so that the verb says what `value` is. */
    export type Answer = {
      [K in WorkerKeys]: {
        type: "answer";
        id: number;
        verb: K;
        value: VerbRT<K>;
      };
    }[WorkerKeys];
    export interface Failed {
      type: "failed";
      id: number;
      message: string;
    }
  }

  export type PageToWorker = PageToWorker.Call;

  export type WorkerToPage =
    | WorkerToPage.Ready
    | WorkerToPage.Broken
    | WorkerToPage.Answer
    | WorkerToPage.Failed;
}
