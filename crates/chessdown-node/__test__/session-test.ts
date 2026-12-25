import type {
  Analysis,
  Answer,
  Ask,
  Asked,
  ChessDown,
  Evaluation,
  Failure,
  OfferedOption,
  Session,
  SessionOutput
} from "@/index.js";
import { ChessTest } from "@/__test__/chess-test.ts";

/** What a conversation is had with, from whichever build a test holds. */
interface Build {
  readonly ChessDown: Pick<typeof ChessDown, "fromFen">;
  readonly Session: new () => Session;
}

/**
 * One line of `sessions.tsv` that says what happens, and the lines after it that say what
 * has to come of it.
 */
interface Said {
  /** Where the line is in the file, counted from 1. */
  readonly line: number;
  readonly command: "do" | "hear";
  readonly rest: string;
  readonly expected: readonly string[];
}

interface ScriptedSession {
  readonly name: string;
  readonly said: readonly Said[];
}

/**
 * Reads the conversations with an engine that the Rust core writes down, and has them again
 * with a build of the binding.
 *
 * `sessions.tsv` holds each conversation a line at a time: what the caller did, or a line
 * the engine wrote, and after each what a session answered with. The top of that file says
 * how each answer is written. A replay does what a line says and writes what the build
 * answers the same way, so the two are compared as text and no field has to be read back.
 * No engine is run: what the engine wrote was recorded once, from Stockfish.
 */
export class SessionTest extends ChessTest {
  /** The conversations of `sessions.tsv`, in the file's order. */
  public get sessions() {
    const sessions = Array.of<{
      name: string;
      said: {
        line: number;
        command: "do" | "hear";
        rest: string;
        expected: string[];
      }[];
    }>();
    this.fixtureLines("sessions.tsv").forEach((text, index) => {
      if (text === "" || text.startsWith("#")) return;
      const line = index + 1;
      const tab = text.indexOf("\t");
      const command = text.slice(0, tab);
      const rest = text.slice(tab + 1);
      if (command === "session") {
        sessions.push({ name: rest, said: [] });
        return;
      }
      const said = sessions.at(-1)?.said;
      if (said === undefined) {
        throw new Error(`sessions.tsv line ${line}: no conversation has begun`);
      }
      if (command === "do" || command === "hear") {
        said.push({ line, command, rest, expected: Array.of<string>() });
        return;
      }
      const before = said.at(-1);
      if (command !== "=" || before === undefined) {
        throw new Error(`sessions.tsv line ${line}: ${command} begins no line`);
      }
      before.expected.push(rest);
    });
    return sessions satisfies ScriptedSession[];
  }

  /** What a caller did: the first word, and then each `name=value`. */
  private fields(rest: string) {
    const [verb = "", ...pairs] = rest.split("\t");
    const fields = new Map<string, string>();
    for (const pair of pairs) {
      const at = pair.indexOf("=");
      if (at > 0) fields.set(pair.slice(0, at), pair.slice(at + 1));
    }
    return { verb, fields };
  }

  /** A field that is a whole number, when the line has it. */
  private whole(fields: Map<string, string>, name: string) {
    const value = fields.get(name);
    return value === undefined ? undefined : Number.parseInt(value, 10);
  }

  /**
   * What a line that asks says, as its words have it: the game's name, where the game
   * started, the moves played in it, and what is asked. `rest` is the line after its `do`.
   */
  public scriptedAsk(rest: string) {
    const { fields } = this.fields(rest);
    const gameId = fields.get("game");
    const fen = fields.get("fen");
    if (gameId === undefined || fen === undefined) {
      throw new Error("an ask names its game and where the game started");
    }
    const ask = {
      ply: this.whole(fields, "ply"),
      limit: {
        depth: this.whole(fields, "depth"),
        nodes: this.whole(fields, "nodes"),
        moveTimeMs: this.whole(fields, "movetime")
      },
      options: {
        threads: this.whole(fields, "threads"),
        lines: this.whole(fields, "lines"),
        wdl: fields.get("wdl") === "true",
        elo: this.whole(fields, "elo"),
        tablebases: fields.get("tablebases")
      },
      fresh: fields.get("fresh") === "true"
    } satisfies Omit<Ask, "gameId">;
    const moves = (fields.get("moves") ?? "")
      .split(" ")
      .filter((move) => move !== "");
    return { gameId, fen, moves, ask };
  }

  /**
   * What a line that asks says to ask: a game begun and played as it says, and what is
   * asked about it.
   */
  public asking(build: Pick<Build, "ChessDown">, rest: string) {
    const { gameId, fen, moves, ask } = this.scriptedAsk(rest);
    const game = build.ChessDown.fromFen(fen);
    for (const move of moves) {
      if (game.play(move).type !== "played") {
        throw new Error(`${move} was not played in ${gameId}`);
      }
    }
    return { game, ask: { ...ask, gameId } satisfies Ask };
  }

  private orDash(value: string | number | boolean | null) {
    return value === null ? "-" : `${value}`;
  }

  /** Several things with a space between them, or `-` for none. */
  private spaced(words: readonly string[]) {
    return words.length === 0 ? "-" : words.join(" ");
  }

  private evaluation(evaluation: Evaluation) {
    switch (evaluation.type) {
      case "centipawns":
        return `cp ${evaluation.value}`;
      case "mate":
        return `mate ${evaluation.winner} ${evaluation.moves}`;
    }
  }

  /** What a line says, or what was found, in thirteen fields. */
  private analysis(analysis: Analysis) {
    const { evaluation, odds } = analysis;
    return [
      this.orDash(analysis.depth),
      this.orDash(analysis.selectiveDepth),
      evaluation === null ? "-" : this.evaluation(evaluation),
      analysis.bound,
      odds === null ? "-" : `${odds.white} ${odds.draw} ${odds.black}`,
      this.orDash(analysis.nodes),
      this.orDash(analysis.nodesPerSecond),
      this.orDash(analysis.hashFull),
      this.orDash(analysis.tablebaseHits),
      this.orDash(analysis.elapsedMs),
      this.lastMove(analysis.best),
      this.spaced(analysis.line.map((move) => `${move.uci}:${move.san}`)),
      this.spaced(analysis.lineUci)
    ].join("\t");
  }

  /** One thing an engine can be set to: its name, its kind, and what the kind has. */
  private offer({ name, kind }: OfferedOption) {
    switch (kind.type) {
      case "check":
        return `${name} check ${this.orDash(kind.default)}`;
      case "spin":
        return `${name} spin ${this.orDash(kind.default)} ${this.orDash(kind.min)} ${this.orDash(kind.max)}`;
      case "combo":
        return `${name} combo ${this.orDash(kind.default)} ${kind.choices.join("/")}`;
      case "button":
        return `${name} button`;
      case "text":
        return `${name} text ${kind.default === "" ? "<empty>" : this.orDash(kind.default)}`;
    }
  }

  private failure(failure: Failure) {
    switch (failure.type) {
      case "gone":
        return `gone ${failure.reason}`;
      case "noMove":
        return "no-move";
      case "notAMove":
        return "not-a-move";
      case "illegal":
        return `illegal ${failure.uci}`;
      case "notOffered":
        return `not-offered ${failure.option}`;
      case "outOfRange":
        return `out-of-range ${failure.option} ${failure.value} ${this.orDash(failure.min)} ${this.orDash(failure.max)}`;
    }
  }

  /** The answer to a request, in the fields after what it was asked about. */
  private answered(answer: Answer) {
    switch (answer.type) {
      case "found":
        return `found\t${this.orDash(answer.engine)}\t${this.analysis(answer.analysis)}`;
      case "over":
        return `over\t${this.status(answer.status)}\t${this.evaluation(answer.evaluation)}`;
      case "cancelled":
        return "cancelled";
      case "failed":
        return `failed\t${this.failure(answer.failure)}\t${answer.message}`;
    }
  }

  /** A request's number and what it was asked about, in five fields. */
  private about(request: number, asked: Asked) {
    return [request, asked.gameId, asked.revision, asked.ply, asked.fen].join(
      "\t"
    );
  }

  /** One thing a session answered with, as a line of `sessions.tsv` has it after its `=`. */
  public output(output: SessionOutput) {
    switch (output.type) {
      case "send":
        return `send\t${output.line}`;
      case "named":
        return [
          "named",
          this.orDash(output.name),
          this.orDash(output.author),
          output.options.length === 0
            ? "-"
            : output.options.map((offered) => this.offer(offered)).join(" | ")
        ].join("\t");
      case "progress":
        return `progress\t${this.about(output.request, output.asked)}\t${output.rank}\t${this.analysis(output.analysis)}`;
      case "answered":
        return `answered\t${this.about(output.request, output.asked)}\t${this.answered(output.answer)}`;
    }
  }

  /**
   * Does what a line says to a session. Gives what the session answered with, and before
   * it, for a line that asks, the number the request was given or that there was none.
   */
  private done(build: Build, session: Session, asked: number[], said: Said) {
    const plain = (outputs: SessionOutput[]) => ({
      first: Array.of<string>(),
      outputs
    });
    if (said.command === "hear") return plain(session.read(said.rest));
    const { verb, fields } = this.fields(said.rest);
    switch (verb) {
      case "start":
        return plain(session.start());
      case "ask": {
        const { game, ask } = this.asking(build, said.rest);
        const accepted = session.ask(game, ask);
        if (accepted === null) {
          return { first: ["none"], outputs: Array.of<SessionOutput>() };
        }
        asked.push(accepted.request);
        return {
          first: [`asked\t${accepted.request}`],
          outputs: accepted.outputs
        };
      }
      case "cancel": {
        const request = asked[(this.whole(fields, "ask") ?? 0) - 1];
        if (request === undefined) {
          throw new Error(`sessions.tsv line ${said.line}: no such ask`);
        }
        return plain(session.cancel(request));
      }
      case "gone":
        return plain(session.gone(fields.get("reason") ?? ""));
      default:
        throw new Error(
          `sessions.tsv line ${said.line}: a caller does not ${verb}`
        );
    }
  }

  /** Does what a line says to a session, and writes what comes of it as the file would. */
  private comeOf(build: Build, session: Session, asked: number[], said: Said) {
    const { first, outputs } = this.done(build, session, asked, said);
    return [...first, ...outputs.map((output) => this.output(output))];
  }

  /**
   * Has a recorded conversation again with a build, and gives everything the build told
   * a caller in it, as the build gave it: each line of a search that has a score, and
   * each answer. This is what something that holds an engine is held against when it
   * cannot be asked for text: it has to tell its caller the same, in the same order.
   */
  public callerHeard(build: Build, scripted: ScriptedSession) {
    const session = new build.Session();
    const asked = Array.of<number>();
    return scripted.said
      .flatMap((said) => this.done(build, session, asked, said).outputs)
      .filter(
        (output) => output.type === "progress" || output.type === "answered"
      );
  }

  /** The lines of one recorded conversation with Stockfish, each with the mark it begins with. */
  public recorded(name: string) {
    const lines = this.fixtureLines("stockfish.txt");
    const from = lines.indexOf(`conversation\t${name}`);
    if (from < 0) throw new Error(`no conversation is named ${name}`);
    const rest = lines.slice(from + 1);
    const end = rest.findIndex((line) => line.startsWith("conversation\t"));
    return (end < 0 ? rest : rest.slice(0, end))
      .filter((line) => /^[<>!]/.test(line))
      .map((line) => [line.charAt(0), line.slice(1).trim()] as const);
  }

  /**
   * Has a recorded conversation again with a build. Gives, for each line of it, what came
   * of the line as the build has it beside what the file says came of it.
   */
  public converse(build: Build, scripted: ScriptedSession) {
    const session = new build.Session();
    const asked = Array.of<number>();
    return scripted.said.map((said) => ({
      line: said.line,
      expected: said.expected,
      actual: this.comeOf(build, session, asked, said)
    }));
  }
}
