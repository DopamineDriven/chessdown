import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { ChessTest } from "@/__test__/chess-test.ts";
import {
  ChessDown,
  line,
  perft,
  perftAsync,
  scharnaglOf,
  startFen
} from "@/index.js";

const chessTest = new ChessTest();

/** The start of ordinary chess, as a FEN spells it. */
const standard = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/** A game with these moves played, each of which has to be taken. */
function played(game: ChessDown, moves: string) {
  for (const move of moves.split(" ")) {
    assert.equal(game.play(move).type, "played", move);
  }
  return game;
}

describe("the scripted games", () => {
  const games = chessTest.games;

  it("should find the games the core scripted", {}, () => {
    assert.ok(games.length > 0);
    assert.ok(games.every((game) => game.steps.length > 0));
  });

  for (const scripted of games) {
    it(`should come to every line of ${scripted.name}`, {}, () => {
      for (const { line, expected, actual } of chessTest.replay(
        ChessDown,
        scripted
      ).lines) {
        assert.equal(actual, expected, `games.tsv line ${line}`);
      }
    });
  }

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
});

describe("the 960 starts", () => {
  const starts = chessTest.starts;

  it("should set up every start as the core does", {}, () => {
    assert.equal(starts.length, 960);
    for (const { id, fen, moves } of starts) {
      assert.equal(startFen(id), fen, `start ${id}`);
      assert.equal(scharnaglOf(fen), id, `start ${id}`);
      assert.equal(ChessDown.startFen(id), fen, `start ${id}`);
      assert.equal(ChessDown.scharnaglOf(fen), id, `start ${id}`);
      const snapshot = ChessDown.start(id).snapshot();
      assert.equal(snapshot.startId, id);
      assert.equal(snapshot.startFen, fen);
      assert.equal(snapshot.live.fen, fen);
      assert.equal(snapshot.live.legalMoves.length, moves, `start ${id}`);
    }
  });

  it(
    "should count the first two moves of every start as the core does",
    {},
    () => {
      for (const { id, fen, moves, replies } of starts) {
        assert.equal(perft(fen, 1), moves, `start ${id}`);
        assert.equal(perft(fen, 2), replies, `start ${id}`);
      }
    }
  );
});

describe("a game's start", () => {
  it("should begin at a start by its number", {}, () => {
    const snapshot = ChessDown.start(518).snapshot();
    assert.partialDeepStrictEqual(snapshot, {
      revision: 0,
      startId: 518,
      startFen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1",
      moves: [],
      canUndo: false,
      canRedo: false,
      status: { type: "ongoing" }
    });
    assert.partialDeepStrictEqual(snapshot.live, {
      ply: 0,
      fen: snapshot.startFen,
      turn: "white",
      check: false,
      lastMove: null,
      repetitions: 1,
      halfmoveClock: 0
    });
    assert.equal(snapshot.live.legalMoves.length, 20);
  });

  it("should keep its start as the game goes on", {}, () => {
    const game = played(ChessDown.start(518), "e2e4 e7e5");
    const snapshot = game.snapshot();
    assert.equal(snapshot.startId, 518);
    assert.equal(snapshot.startFen, startFen(518));
    assert.notEqual(snapshot.live.fen, snapshot.startFen);
  });

  it("should refuse a number that names no start", {}, () => {
    for (const number of [960, -1, 518.5, Number.NaN, Infinity]) {
      assert.throws(
        () => ChessDown.start(number),
        /a whole number from 0 to 959/,
        `${number}`
      );
      assert.throws(() => startFen(number), /a whole number from 0 to 959/);
    }
  });

  it("should begin at any position a FEN gives", {}, () => {
    const snapshot = ChessDown.fromFen(
      "4k3/8/8/8/8/8/8/4K2R b H - 12 30"
    ).snapshot();
    assert.equal(snapshot.startId, null);
    assert.equal(snapshot.startFen, "4k3/8/8/8/8/8/8/4K2R b H - 12 30");
    assert.equal(snapshot.live.turn, "black");
    assert.equal(snapshot.live.halfmoveClock, 12);
  });

  it("should know a start that is given as a FEN", {}, () => {
    assert.equal(ChessDown.fromFen(standard).snapshot().startId, 518);
    assert.equal(scharnaglOf(standard), 518);
    assert.equal(scharnaglOf("4k3/8/8/8/8/8/8/4K2R w H - 0 1"), null);
  });

  it("should refuse a FEN that holds no position, and say why", {}, () => {
    assert.throws(
      () => ChessDown.fromFen("not a position"),
      /a FEN has six fields and this has 3/
    );
    // Two kings of one color: each field is well formed and they make no position.
    assert.throws(
      () => ChessDown.fromFen("4K3/8/8/8/8/8/8/4K3 w - - 0 1"),
      /kings/
    );
    assert.throws(() => scharnaglOf("not a position"), /six fields/);
  });
});

describe("play", () => {
  it("should tell a castle in full", {}, () => {
    const game = ChessDown.fromFen("4k3/8/8/8/8/8/8/6KR w H - 0 1");
    const result = game.play("g1h1");
    assert.equal(result.type, "played");
    if (result.type !== "played") return;
    assert.equal(result.snapshot.revision, 1);
    assert.deepEqual(result.snapshot.live.lastMove, {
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
    // The move is the last of the game's moves, and the game is where the move left it.
    assert.deepEqual(result.snapshot.moves, [result.snapshot.live.lastMove]);
    assert.equal(result.snapshot.live.fen, "4k3/8/8/8/8/8/8/5RK1 b - - 1 1");
    assert.deepEqual(game.snapshot(), result.snapshot);
  });

  it(
    "should tell a pawn taken in passing by the square it stood on",
    {},
    () => {
      const game = played(
        ChessDown.fromFen("4k3/8/8/8/3p4/8/4P3/4K3 w - - 0 1"),
        "e2e4 d4e3"
      );
      assert.partialDeepStrictEqual(game.snapshot().live.lastMove, {
        uci: "d4e3",
        san: "dxe3",
        piece: "pawn",
        captured: "pawn",
        promotion: null,
        kind: { type: "enPassant", pawn: "e4" }
      });
    }
  );

  it("should tell what a pawn becomes and what it took", {}, () => {
    const game = played(
      ChessDown.fromFen("1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1"),
      "a7b8q"
    );
    assert.deepEqual(game.snapshot().live.lastMove, {
      uci: "a7b8q",
      san: "axb8=Q+",
      from: "a7",
      to: "b8",
      piece: "pawn",
      captured: "rook",
      promotion: "queen",
      kind: { type: "normal" },
      fen: "1Q2k3/8/8/8/8/8/8/4K3 b - - 0 1"
    });
    assert.equal(game.snapshot().live.check, true);
  });

  it("should list every legal move with its notation", {}, () => {
    const moves = ChessDown.fromFen("4k3/8/8/8/8/8/8/6KR w H - 0 1")
      .snapshot()
      .live.legalMoves.map((move) => `${move.uci} ${move.san}`)
      .sort();
    assert.deepEqual(moves, [
      "g1f1 Kf1",
      "g1f2 Kf2",
      "g1g2 Kg2",
      "g1h1 O-O",
      "g1h2 Kh2",
      "h1h2 Rh2",
      "h1h3 Rh3",
      "h1h4 Rh4",
      "h1h5 Rh5",
      "h1h6 Rh6",
      "h1h7 Rh7",
      "h1h8 Rh8+"
    ]);
  });

  it("should give back a refusal and not throw", {}, () => {
    const game = ChessDown.start(518);
    assert.deepEqual(game.play("e2e5"), {
      type: "rejected",
      reason: "illegal"
    });
    assert.deepEqual(game.play("e2e9"), {
      type: "rejected",
      reason: "malformed"
    });
    assert.deepEqual(game.play(""), { type: "rejected", reason: "malformed" });
    assert.equal(game.snapshot().revision, 0);

    const mated = played(ChessDown.start(518), "f2f3 e7e5 g2g4 d8h4");
    assert.deepEqual(mated.play("a2a3"), {
      type: "rejected",
      reason: "gameOver"
    });
    // Text that is no move is called that, whether or not the game has ended.
    assert.deepEqual(mated.play("a2a9"), {
      type: "rejected",
      reason: "malformed"
    });
  });
});

describe("the squares of a move", () => {
  it(
    "should name each of the 64 squares as the move's own text does",
    {},
    () => {
      // A rook on the a-file of each rank in turn, with the kings on two other ranks: the rook
      // leaves its square for every other square of its rank.
      const ranks = [1, 2, 3, 4, 5, 6, 7, 8];
      const seen = new Set<string>();
      for (const rank of ranks) {
        const others = ranks.filter((other) => other !== rank);
        const [white, black] = [others.at(0), others.at(-1)];
        const fen = ranks
          .toReversed()
          .map((row) =>
            row === rank
              ? "R7"
              : row === white
                ? "7K"
                : row === black
                  ? "5k2"
                  : "8"
          )
          .join("/");
        const moves = ChessDown.fromFen(`${fen} w - - 0 1`).snapshot().live
          .legalMoves;
        for (const move of moves) {
          assert.equal(move.from, move.uci.slice(0, 2), move.uci);
          assert.equal(move.to, move.uci.slice(2, 4), move.uci);
          seen.add(move.from).add(move.to);
        }
      }
      assert.equal(seen.size, 64);
    }
  );
});

describe("the status of a game", () => {
  it("should name the winner of a mate", {}, () => {
    const game = played(ChessDown.start(518), "f2f3 e7e5 g2g4 d8h4");
    assert.deepEqual(game.snapshot().status, {
      type: "checkmate",
      winner: "black"
    });
  });

  it("should name each reason a game is drawn", {}, () => {
    const drawn = [
      ["7k/8/6K1/8/8/8/8/5Q2 w - - 0 1", "f1f7", "stalemate"],
      ["8/8/8/8/2k5/4p3/4K3/8 w - - 0 1", "e2e3", "insufficientMaterial"],
      ["4k3/8/8/8/8/8/8/R3K3 w - - 148 100", "a1a2 e8d8", "seventyFiveMoves"],
      [
        standard,
        Array.from({ length: 4 }, () => "g1f3 g8f6 f3g1 f6g8").join(" "),
        "fivefoldRepetition"
      ]
    ] as const;
    for (const [fen, moves, reason] of drawn) {
      const game = played(ChessDown.fromFen(fen), moves);
      assert.deepEqual(game.snapshot().status, { type: "draw", reason }, fen);
    }
  });

  it("should count how often a position has stood", {}, () => {
    const game = played(ChessDown.start(518), "g1f3 g8f6 f3g1 f6g8");
    assert.equal(game.snapshot().live.repetitions, 2);
    assert.equal(game.snapshot().live.halfmoveClock, 4);
  });
});

describe("undo, redo and inspect", () => {
  it("should take a move back and put it back", {}, () => {
    const game = played(ChessDown.start(518), "e2e4 e7e5");
    const undone = game.undo();
    assert.partialDeepStrictEqual(undone, {
      revision: 3,
      canUndo: true,
      canRedo: true
    });
    assert.deepEqual(
      undone.moves.map((move) => move.san),
      ["e4"]
    );
    const redone = game.redo();
    assert.partialDeepStrictEqual(redone, {
      revision: 4,
      canUndo: true,
      canRedo: false
    });
    assert.deepEqual(
      redone.moves.map((move) => move.san),
      ["e4", "e5"]
    );
    // With nothing to put back the game is as it was, its revision included.
    assert.deepEqual(game.redo(), redone);
  });

  it("should look at an earlier position and change nothing", {}, () => {
    const game = played(ChessDown.start(518), "e2e4 e7e5");
    const before = game.snapshot();
    const seen = game.inspect(1);
    assert.partialDeepStrictEqual(seen, {
      ply: 1,
      fen: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b HAha - 0 1",
      turn: "black",
      lastMove: { uci: "e2e4", san: "e4" }
    });
    assert.deepEqual(game.inspect(2), before.live);
    assert.equal(game.inspect(3), null);
    assert.deepEqual(game.snapshot(), before);
  });

  it("should refuse a ply that is no whole number", {}, () => {
    const game = ChessDown.start(518);
    for (const ply of [0.5, -1, Number.NaN]) {
      assert.throws(() => game.inspect(ply), /ply must be a whole number/);
    }
  });
});

describe("pgn", () => {
  it("should write a game with its start and its moves", {}, () => {
    const game = played(ChessDown.start(518), "e2e4 e7e5 g1f3");
    assert.equal(
      game.pgn([
        { name: "White", value: "Ada" },
        { name: "Black", value: "Bob" }
      ]),
      [
        '[Event "?"]',
        '[Site "?"]',
        '[Date "????.??.??"]',
        '[Round "?"]',
        '[White "Ada"]',
        '[Black "Bob"]',
        '[Result "*"]',
        '[Variant "Chess960"]',
        '[SetUp "1"]',
        '[FEN "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1"]',
        "",
        "1. e4 e5 2. Nf3 *",
        ""
      ].join("\n")
    );
  });

  it("should take the result from the caller or from the board", {}, () => {
    const resigned = played(ChessDown.start(518), "e2e4");
    assert.match(
      resigned.pgn([{ name: "Result", value: "0-1" }]),
      /\[Result "0-1"\][^]*\n1\. e4 0-1\n$/
    );
    const mated = played(ChessDown.start(518), "f2f3 e7e5 g2g4 d8h4");
    assert.match(
      mated.pgn(),
      /\[Result "0-1"\][^]*\n1\. f3 e5 2\. g4 Qh4# 0-1\n$/
    );
  });
});

describe("line", () => {
  it("should tell each move of a line in full, without a game", {}, () => {
    const told = line(standard, ["e2e4", "e7e5", "g1f3"]);
    assert.equal(told.type, "described");
    assert.deepEqual(
      told.moves.map((move) => `${move.uci} ${move.san}`),
      ["e2e4 e4", "e7e5 e5", "g1f3 Nf3"]
    );
    assert.equal(
      told.moves.at(-1)?.fen,
      "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b HAha - 1 2"
    );
    assert.deepEqual(line(standard, []), { type: "described", moves: [] });
  });

  it("should say where a line stops being legal", {}, () => {
    const told = line(standard, ["e2e4", "e2e4", "e7e5"]);
    assert.partialDeepStrictEqual(told, {
      type: "rejected",
      reason: "illegal",
      index: 1
    });
    assert.deepEqual(
      told.moves.map((move) => move.san),
      ["e4"]
    );
    assert.partialDeepStrictEqual(line(standard, ["e2e9"]), {
      type: "rejected",
      reason: "malformed",
      index: 0,
      moves: []
    });
  });

  it("should refuse a FEN that holds no position", {}, () => {
    assert.throws(() => line("not a position", ["e2e4"]), /six fields/);
  });
});

describe("what the class answers as the functions do", () => {
  it("should name a start and number one without a game", {}, () => {
    assert.equal(ChessDown.startFen(518), startFen(518));
    assert.equal(ChessDown.scharnaglOf(standard), 518);
    assert.equal(ChessDown.scharnaglOf("4k3/8/8/8/8/8/8/4K2R w H - 0 1"), null);
    assert.throws(
      () => ChessDown.startFen(960),
      /a whole number from 0 to 959/
    );
    assert.throws(() => ChessDown.scharnaglOf("not a position"), /six fields/);
  });

  it("should tell a line from where the game stands", {}, () => {
    const game = played(ChessDown.start(518), "e2e4");
    const told = game.line(["e7e5", "g1f3"]);
    assert.deepEqual(
      told.moves.map((move) => move.san),
      ["e5", "Nf3"]
    );
    assert.deepEqual(told, line(game.snapshot().live.fen, ["e7e5", "g1f3"]));
    // White's move again is no move for Black, who is to play.
    assert.partialDeepStrictEqual(game.line(["e7e5", "e7e5"]), {
      type: "rejected",
      reason: "illegal",
      index: 1
    });
    assert.partialDeepStrictEqual(game.line(["e2e9"]), {
      type: "rejected",
      reason: "malformed",
      index: 0
    });
    // Telling a line plays nothing.
    assert.equal(game.snapshot().revision, 1);
    // A move taken back is not where the game stands.
    game.undo();
    assert.equal(game.line(["e2e4"]).type, "described");
  });

  it("should count from where the game stands", {}, () => {
    const game = ChessDown.start(518);
    assert.deepEqual(
      [0, 1, 2, 3].map((depth) => game.perft(depth)),
      [1, 20, 400, 8902]
    );
    played(game, "e2e4 e7e5 g1f3");
    const fen = game.snapshot().live.fen;
    assert.equal(game.perft(1), game.snapshot().live.legalMoves.length);
    assert.equal(game.perft(3), perft(fen, 3));
    // The count is of the game's own position, which is no longer its start.
    assert.notEqual(game.perft(3), 8902);
    assert.throws(() => game.perft(1.5), /depth must be a whole number/);
  });

  it(
    "should count off the main thread from where the game stood when asked",
    {},
    async () => {
      const game = ChessDown.start(518);
      const counting = game.perftAsync(4);
      // The game goes on while the count is made. The count is of the position it was asked of.
      played(game, "e2e4 e7e5");
      assert.equal(await counting, 197281);
      assert.equal(
        await game.perftAsync(3),
        perft(game.snapshot().live.fen, 3)
      );
      assert.throws(() => game.perftAsync(-1), /depth must be a whole number/);
    }
  );
});

describe("perft", () => {
  it(
    "should count the moves of ordinary chess as everyone counts them",
    {},
    () => {
      assert.deepEqual(
        [1, 2, 3, 4].map((depth) => perft(standard, depth)),
        [20, 400, 8902, 197281]
      );
      assert.equal(perft(standard, 0), 1);
      // The position known as Kiwipete, which has castles, a pin and a promotion in reach.
      const kiwipete =
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
      assert.deepEqual(
        [1, 2, 3].map((depth) => perft(kiwipete, depth)),
        [48, 2039, 97862]
      );
    }
  );

  it("should count off the main thread as it does on it", {}, async () => {
    assert.equal(await perftAsync(standard, 4), 197281);
  });

  it(
    "should refuse a depth that is no whole number and a FEN that is no position",
    {},
    async () => {
      assert.throws(() => perft(standard, 1.5), /depth must be a whole number/);
      assert.throws(() => perft(standard, -1), /depth must be a whole number/);
      assert.throws(() => perft("not a position", 1), /six fields/);
      // What is wrong with the arguments is thrown where they are passed, and not from a promise.
      assert.throws(
        () => perftAsync(standard, 1.5),
        /depth must be a whole number/
      );
    }
  );
});
