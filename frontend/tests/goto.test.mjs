// Go-to-row: digits only, 1-based in, 0-based out, clamped to the sheet.
import test from "node:test";
import assert from "node:assert/strict";
import { parseRowNumber } from "../src/lib/goto.ts";

test("converts a 1-based row number to an index", () => {
  assert.deepEqual(parseRowNumber("42", 6003), { row: 41, shown: 42 });
  assert.deepEqual(parseRowNumber("1", 6003), { row: 0, shown: 1 });
});

test("clamps past the end instead of scrolling nowhere", () => {
  assert.deepEqual(parseRowNumber("999999", 6003), { row: 6002, shown: 6003 });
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
