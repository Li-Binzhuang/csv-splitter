// Row-number gutter widens with the largest row label.
import test from "node:test";
import assert from "node:assert/strict";
import { ROW_NUMBER_MIN_WIDTH, rowNumberGutterLabel, rowNumberWidth } from "../src/lib/rownumber.ts";

test("row-number gutter fits the total row count", () => {
  assert.equal(rowNumberWidth(0), ROW_NUMBER_MIN_WIDTH);
  assert.equal(rowNumberWidth(20), ROW_NUMBER_MIN_WIDTH);
  assert.equal(rowNumberWidth(5_000_000), 36 + 7 * 8);
  assert.ok(rowNumberWidth(5_000_000) > ROW_NUMBER_MIN_WIDTH);
  assert.equal(rowNumberGutterLabel(5_000_000), "92px 行号列");
});
