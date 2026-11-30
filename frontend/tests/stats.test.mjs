// Stats presentation: percentages and compact numbers derived from /stats.
import test from "node:test";
import assert from "node:assert/strict";
import { emptyShare, formatNumber, formatShare, topValues } from "../src/lib/stats.ts";

const column = {
  name: "amount",
  rows: 6003,
  ragged: 0,
  empty: 0,
  nonEmpty: 6003,
  distinct: 6000,
  numeric: { count: 6003, min: 0, max: 5999, sum: 0, mean: 2999.5, median: 3000 },
  top: [["0", 2], ["1", 1], ["2", 1], ["3", 1]],
};

test("empty share is a fraction of rows", () => {
  assert.equal(emptyShare(column), 0);
  assert.equal(emptyShare({ ...column, empty: 600, rows: 6000 }), 0.1);
  assert.equal(emptyShare({ ...column, rows: 0 }), 0, "empty sheet never divides by zero");
});

test("shares render as one-decimal percentages", () => {
  assert.equal(formatShare(0), "0.0%");
  assert.equal(formatShare(0.1234), "12.3%");
  assert.equal(formatShare(-1), "0.0%", "negative share is clamped");
});

test("numbers are compact and missing values are a dash", () => {
  assert.equal(formatNumber(2999.5), "3000");
  assert.equal(formatNumber(1.25), "1.250");
  assert.equal(formatNumber(null), "—");
  assert.equal(formatNumber(undefined), "—");
  assert.equal(formatNumber(Number.NaN), "—");
});

test("top values are capped", () => {
  assert.equal(topValues(column).length, 3);
  assert.deepEqual(topValues(column)[0], ["0", 2]);
});
