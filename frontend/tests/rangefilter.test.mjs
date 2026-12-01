// Numeric range filtering: the clauses carry exactly the two slider bounds, a
// full-range pick filters nothing, and the description reads in words.
import test from "node:test";
import assert from "node:assert/strict";
import {
  boundsLabel,
  boundsSql,
  buildRangeFilter,
  clampRange,
  describeRange,
  formatBound,
  parseBounds,
  sliderStep,
  tidyBound,
} from "../src/lib/rangefilter.ts";

const bounds = { lo: 103, hi: 89998 };

// Acceptance for area FC: the generated clause carries the slider's bounds.
test("the clauses carry exactly the chosen bounds", () => {
  const clauses = buildRangeFilter("amount", { lo: 1000, hi: 5000 }, bounds);
  assert.deepEqual(clauses, ["amount>=1000", "amount<=5000"]);
  const parsed = clauses.map((clause) => clause.replace(/[^0-9.-]/g, ""));
  assert.deepEqual(parsed, ["1000", "5000"], "numbers survive verbatim");
});

test("a bound at the column edge adds no clause; a full range filters nothing", () => {
  assert.deepEqual(buildRangeFilter("amount", { lo: 103, hi: 5000 }, bounds), ["amount<=5000"]);
  assert.deepEqual(buildRangeFilter("amount", { lo: 1000, hi: 89998 }, bounds), ["amount>=1000"]);
  assert.deepEqual(buildRangeFilter("amount", { lo: 103, hi: 89998 }, bounds), []);
  assert.deepEqual(buildRangeFilter("", { lo: 1, hi: 2 }, bounds), []);
});

test("picks are clamped into the column range, reversed ends included", () => {
  assert.deepEqual(clampRange({ lo: -50, hi: 999999 }, bounds), { lo: 103, hi: 89998 });
  assert.deepEqual(clampRange({ lo: 800, hi: 200 }, bounds), { lo: 200, hi: 800 });
  assert.deepEqual(clampRange({ lo: 0, hi: 0 }, bounds), { lo: 103, hi: 103 });
});

test("decimal ranges keep their precision and format cleanly", () => {
  const money = { lo: 0.01, hi: 999.99 };
  const clauses = buildRangeFilter("amount", { lo: 10.5, hi: 20.25 }, money);
  assert.deepEqual(clauses, ["amount>=10.5", "amount<=20.25"]);
  assert.equal(formatBound(10.5), "10.5");
  assert.equal(formatBound(1000), "1000");
  assert.equal(formatBound(1.23456789), "1.234568");
  assert.ok(sliderStep(money) <= 9.9999);
  assert.ok(sliderStep(bounds) >= 1);
});

test("the description reads as a sentence", () => {
  assert.equal(describeRange("amount", { lo: 200, hi: 900 }, bounds), "amount 介于 200 与 900 之间");
  assert.equal(describeRange("amount", { lo: 103, hi: 900 }, bounds), "amount 不大于 900");
  assert.equal(describeRange("amount", { lo: 900, hi: 89998 }, bounds), "amount 不小于 900");
  assert.equal(describeRange("amount", { lo: 103, hi: 89998 }, bounds), "amount 不限范围");
  assert.equal(boundsLabel({ lo: 103, hi: 89998 }), "范围 103 – 89,998");
});

test("bounds come back from the query result defensively", () => {
  assert.deepEqual(parseBounds([["103", "89998"]]), { lo: 103, hi: 89998 });
  assert.deepEqual(parseBounds([["0.01", "999.99"]]), { lo: 0.01, hi: 999.99 });
  assert.equal(parseBounds([]), null, "no row");
  assert.equal(parseBounds([["", ""]]), null, "empty cell");
  assert.equal(parseBounds([["5"]]), null, "half a row");
  assert.equal(parseBounds([["9", "1"]]), null, "reversed bounds");
  assert.equal(tidyBound(5, bounds), 103, "tidying clamps");
  assert.equal(boundsSql('we"ird'), 'SELECT MIN("we""ird") AS lo, MAX("we""ird") AS hi FROM t');
});
