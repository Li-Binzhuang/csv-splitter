// Row jump: 1-based input, clamping and target index.
import test from "node:test";
import assert from "node:assert/strict";
import { parseRowNumber, rowJumpLabel, rowJumpTarget } from "../src/lib/rowjump.ts";

test("row jump maps 1-based input to a zero-based start", () => {
  assert.equal(parseRowNumber("42", 100), 42);
  assert.equal(rowJumpTarget("42", 100), 41);
  assert.equal(parseRowNumber("0", 10), 1);
  assert.equal(rowJumpTarget("200", 10), 9);
  assert.equal(rowJumpTarget("row", 10), null);
  assert.equal(rowJumpTarget("5", 0), null);
  assert.equal(rowJumpLabel(3, 10), "行 3 / 10");
  assert.equal(rowJumpLabel(null, 10), "行号 1–10");
});
