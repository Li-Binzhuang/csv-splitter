// Go-to-row: digits only, 1-based in, 0-based out, clamped to the sheet.
import test from "node:test";
import assert from "node:assert/strict";
import { parseJump, parseRowNumber } from "../src/lib/goto.ts";

test("converts a 1-based row number to an index", () => {
  assert.deepEqual(parseRowNumber("42", 6003), { row: 41, shown: 42, col: null });
  assert.deepEqual(parseRowNumber("1", 6003), { row: 0, shown: 1, col: null });
});

test("clamps past the end instead of scrolling nowhere", () => {
  assert.deepEqual(parseRowNumber("999999", 6003), { row: 6002, shown: 6003, col: null });
});

test("refuses non-integers and zero", () => {
  assert.equal(parseRowNumber("", 10), null);
  assert.equal(parseRowNumber("  ", 10), null);
  assert.equal(parseRowNumber("0", 10), null);
  assert.equal(parseRowNumber("-3", 10), null);
  assert.equal(parseRowNumber("3.5", 10), null);
  assert.equal(parseRowNumber("abc", 10), null);
});

test("an empty sheet has nowhere to go", () => {
  assert.equal(parseRowNumber("1", 0), null);
});

test("an A1-style address lands on the same row the grid shows", () => {
  const target = parseJump("A42", 6003, 4);
  assert.deepEqual(target, { row: 40, shown: 41, col: 0 });
  assert.equal(parseJump("B7", 6003, 4)?.col, 1);
  assert.deepEqual(parseJump("42", 6003, 4), { row: 41, shown: 42, col: null });
});

test("an address past the last column is refused", () => {
  assert.equal(parseJump("Z42", 6003, 4), null);
  assert.equal(parseJump("A1", 6003, 4), null, "row 1 is the header line");
});
