import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";
import * as binding from "@d0paminedriven/chessdown-wasm/threadless";
import { createInstance } from "@d0paminedriven/chessdown-wasm/workerd";
import { wasmSuite } from "@/wasm/__test__/suite.ts";

wasmSuite(binding, binding.__napiBindingTarget satisfies "wasm32-wasip1");

describe("the entry for a worker runtime", () => {
  it("should start from a module its caller compiled", {}, async () => {
    // A worker runtime hands the module over already compiled, and reads no
    // file: here the file is read and compiled first, as that runtime would.
    const path = fileURLToPath(
      import.meta.resolve("@d0paminedriven/chessdown-wasm/wasm.wasm")
    );
    const instance = await createInstance(
      await WebAssembly.compile(await readFile(path))
    );
    try {
      assert.equal(instance.exports.__napiBindingTarget, "wasm32-wasip1");
      const game = instance.exports.ChessDown.fromFen(
        "4k3/8/8/8/8/8/8/6KR w H - 0 1"
      );
      const played = game.play("g1h1");
      assert.ok(played.type === "played");
      assert.equal(played.snapshot.live.lastMove?.san, "O-O");
      assert.equal(played.snapshot.live.fen, "4k3/8/8/8/8/8/8/5RK1 b - - 1 1");
    } finally {
      await instance.dispose();
    }
  });
});
