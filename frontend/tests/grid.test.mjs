// A1-style addresses: the formula bar's reference box and the name box parser.
import test from "node:test";
import assert from "node:assert/strict";
import { cellAddress, columnIndex, columnLetter, parseAddress } from "../src/lib/grid.ts";

test("column letters handle the AA boundary", () => {
  assert.equal(columnLetter(0), "A");
  assert.equal(columnLetter(25), "Z");
  assert.equal(columnLetter(26), "AA");
  assert.equal(columnIndex("AA"), 26);
  assert.equal(columnIndex("a"), 0);
  assert.equal(columnIndex("7"), null);
});

test("the first data row is line 2", () => {
  assert.equal(cellAddress(0, 1), "B2");
  assert.deepEqual(parseAddress("B2"), { row: 0, col: 1 });
  assert.deepEqual(parseAddress("aa10"), { row: 8, col: 26 });
});

test("headers and junk are rejected", () => {
  assert.equal(parseAddress("A1"), null);
  assert.equal(parseAddress("B"), null);
  assert.equal(parseAddress("2"), null);
});
