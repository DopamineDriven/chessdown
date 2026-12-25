import type {
  ChessDown,
  Described,
  DrawReason,
  GameSnapshot,
  MoveKind,
  Rejection,
  Role,
  Status
} from "@/index.js";
import { WorkupService } from "@/__test__/workup.ts";

/** What a game is begun with, from whichever build a test holds. */
type Begin = Pick<typeof ChessDown, "start" | "fromFen">;

type Command = "start" | "fen" | "play" | "undo" | "redo" | "inspect";

/** One line of `games.tsv`: what is to be done, and the whole line the game has to come to. */
interface Step {
  /** Where the line is in the file, counted from 1. */
  readonly line: number;
  readonly command: Command;
  readonly argument: string;
  readonly expected: string;
}

interface ScriptedGame {
  readonly name: string;
  readonly steps: readonly Step[];
}

/**
 * Reads the fixtures the Rust core writes, and plays them back through a build of the binding.
 *
 * `games.tsv` holds scripted games, a line for each command: the command, its argument, and
 * the game after it in twelve more fields. The top of that file says what each field is. A
 * replay does what a line's first two fields say and writes the line again from what the
 * build answers, so the two are compared as text and no field has to be read back.
 */
export class ChessTest extends WorkupService {
  public get fixturePaths() {
    return {
      "games.tsv": "__test__/fixtures/games.tsv",
      "games.pgn": "__test__/fixtures/games.pgn",
      "starts.tsv": "__test__/fixtures/starts.tsv",
      "sessions.tsv": "__test__/fixtures/sessions.tsv",
      "stockfish.txt": "__test__/fixtures/stockfish.txt"
    } as const;
  }

  /** The letter `games.tsv` has for each kind of piece. */
  private get roleLetters() {
    return {
      pawn: "p",
      knight: "n",
      bishop: "b",
      rook: "r",
      queen: "q",
      king: "k"
    } as const satisfies Record<Role, string>;
  }

  /** The words `games.tsv` has for each reason a game is drawn. */
  private get drawWords() {
    return {
      stalemate: "stalemate",
      insufficientMaterial: "insufficient-material",
      fivefoldRepetition: "fivefold-repetition",
      seventyFiveMoves: "seventy-five-moves"
    } as const satisfies Record<DrawReason, string>;
  }

  /** The word `games.tsv` has for each reason a move is refused. */
  private get refusalWords() {
    return {
      malformed: "malformed",
      illegal: "illegal",
      gameOver: "game-over"
    } as const satisfies Record<Rejection, string>;
  }

  /** A fixture's text as lines, however the checkout ends them. */
  public fixtureLines(name: keyof typeof this.fixturePaths) {
    return this.fileToBuffer(this.fixturePaths[name])
      .toString("utf-8")
      .split(/\r?\n/);
  }

  private isCommand(word: string) {
    return (
      word === "start" ||
      word === "fen" ||
      word === "play" ||
      word === "undo" ||
      word === "redo" ||
      word === "inspect"
    );
  }

  /** The scripted games of `games.tsv`, in the file's order. */
  public get games() {
    const games = Array.of<{ name: string; steps: Step[] }>();
    this.fixtureLines("games.tsv").forEach((expected, index) => {
      if (expected === "" || expected.startsWith("#")) return;
      const line = index + 1;
      const [command, argument] = expected.split("\t");
      if (command === undefined || argument === undefined) {
        throw new Error(`games.tsv line ${line}: a command and its argument`);
      }
      if (command === "game") {
        games.push({ name: argument, steps: Array.of<Step>() });
        return;
      }
      const game = games.at(-1);
      if (game === undefined || !this.isCommand(command)) {
        throw new Error(`games.tsv line ${line}: ${command} begins no game`);
      }
      game.steps.push({ line, command, argument, expected });
    });
    return games satisfies ScriptedGame[];
  }

  /**
   * The lines of `starts.tsv`: a start's number, its position, how many moves White has, and
   * how many ways the first two moves can go.
   */
  public get starts() {
    return this.fixtureLines("starts.tsv")
      .filter((text) => text !== "" && !text.startsWith("#"))
      .map((text) => {
        const [id, fen, moves, replies] = text.split("\t");
        if (
          id === undefined ||
          fen === undefined ||
          moves === undefined ||
          replies === undefined
        ) {
          throw new Error(`starts.tsv: four fields are expected in ${text}`);
        }
        return {
          id: Number.parseInt(id, 10),
          fen,
          moves: Number.parseInt(moves, 10),
          replies: Number.parseInt(replies, 10)
        };
      });
  }

  /** The games of `games.pgn` as one text, with its lines ended the one way. */
  public get pgn() {
    return this.fixtureLines("games.pgn").join("\n");
  }

  protected status(status: Status) {
    switch (status.type) {
      case "ongoing":
        return "ongoing";
      case "checkmate":
        return `checkmate ${status.winner}`;
      case "draw":
        return `draw ${this.drawWords[status.reason]}`;
    }
  }

  private kind(kind: MoveKind) {
    switch (kind.type) {
      case "normal":
        return "normal";
      case "enPassant":
        return `en-passant ${kind.pawn}`;
      case "castle":
        return `castle ${kind.wing} ${kind.kingTo} ${kind.rookFrom} ${kind.rookTo}`;
    }
  }

  /** A move as field 13 of a line has it. */
  protected lastMove(move: Described | null) {
    if (move === null) return "-";
    const captured =
      move.captured === null ? "-" : this.roleLetters[move.captured];
    return `${move.uci} ${move.san} ${this.roleLetters[move.piece]} ${captured} ${this.kind(move.kind)}`;
  }

  /** A line of `games.tsv`, written from what a build answered. */
  private render(
    step: Step,
    outcome: string,
    snapshot: GameSnapshot,
    view = snapshot.live
  ) {
    const moves = view.legalMoves
      .map((move) => `${move.uci}:${move.san}`)
      .sort();
    return [
      step.command,
      step.argument,
      outcome,
      snapshot.revision,
      snapshot.startId ?? "-",
      this.status(snapshot.status),
      snapshot.canUndo,
      snapshot.canRedo,
      view.ply,
      view.fen,
      view.check,
      view.repetitions,
      this.lastMove(view.lastMove),
      moves.length === 0 ? "-" : moves.join(" ")
    ].join("\t");
  }

  /** Does what a line says to a game, and writes the line from what comes back. */
  private answer(game: ChessDown, step: Step) {
    switch (step.command) {
      case "start":
      case "fen":
        return this.render(step, "ok", game.snapshot());
      case "play": {
        const played = game.play(step.argument);
        return played.type === "played"
          ? this.render(step, "played", played.snapshot)
          : this.render(
              step,
              this.refusalWords[played.reason],
              game.snapshot()
            );
      }
      case "undo":
      case "redo": {
        const before = game.snapshot().revision;
        const snapshot = step.command === "undo" ? game.undo() : game.redo();
        const outcome = snapshot.revision === before ? "nothing" : "done";
        return this.render(step, outcome, snapshot);
      }
      case "inspect": {
        const seen = game.inspect(Number.parseInt(step.argument, 10));
        const snapshot = game.snapshot();
        return seen === null
          ? this.render(step, "nothing", snapshot)
          : this.render(step, "seen", snapshot, seen);
      }
    }
  }

  /**
   * Plays a scripted game through a build. Gives each line as the build has it beside the
   * line as the file has it, and the game as the script leaves it.
   */
  public replay(begin: Begin, scripted: ScriptedGame) {
    const lines = Array.of<{
      line: number;
      expected: string;
      actual: string;
    }>();
    let game: ChessDown | undefined;
    for (const step of scripted.steps) {
      if (step.command === "start") {
        game = begin.start(Number.parseInt(step.argument, 10));
      } else if (step.command === "fen") {
        game = begin.fromFen(step.argument);
      }
      if (game === undefined) {
        throw new Error(`games.tsv line ${step.line}: no game has begun`);
      }
      lines.push({
        line: step.line,
        expected: step.expected,
        actual: this.answer(game, step)
      });
    }
    if (game === undefined) {
      throw new Error(`${scripted.name} has no lines`);
    }
    return { lines, game };
  }

  /** What a game answers to a line's command, as it answers it. */
  private told(game: ChessDown, step: Step) {
    switch (step.command) {
      case "start":
      case "fen":
        return game.snapshot();
      case "play":
        return game.play(step.argument);
      case "undo":
        return game.undo();
      case "redo":
        return game.redo();
      case "inspect":
        return game.inspect(Number.parseInt(step.argument, 10));
    }
  }

  /**
   * Plays a scripted game through a build and gives, for each line, what the build answered
   * and the game as it then stood. This is what a worker on a page is held against: it
   * reports the same two things for the same lines.
   */
  public asked(begin: Begin, scripted: ScriptedGame) {
    let game: ChessDown | undefined;
    return scripted.steps.map((step) => {
      if (step.command === "start") {
        game = begin.start(Number.parseInt(step.argument, 10));
      } else if (step.command === "fen") {
        game = begin.fromFen(step.argument);
      }
      if (game === undefined) {
        throw new Error(`games.tsv line ${step.line}: no game has begun`);
      }
      return { answer: this.told(game, step), after: game.snapshot() };
    });
  }
}
