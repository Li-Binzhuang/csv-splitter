// Sampled status line: compact numbers and column lookup.
import test from "node:test";
import assert from "node:assert/strict";
import { compact, lineFor, statLine } from "../src/lib/statline.ts";

test("large values stay short in the status bar", () => {
  assert.equal(compact(1_258_519_2861), "12.59B");
  assert.equal(compact(2_517_038.57), "2.52M");
  assert.equal(compact(48_500), "48.5K");
  assert.equal(compact(145.93), "146");
});

test("the line names the column, the sample size and both aggregates", () => {
  assert.equal(
    statLine({ column: "amount", sampled: 5000, aggregate: { count: 5000, sum: 1_258_519_2861, mean: 2_517_038.57 } }),
    "amount · 采样 5,000 行 · sum 12.59B · mean 2.52M",
  );
});

test("text columns and unknown columns produce no line", () => {
  const columns = [
    { name: "amount", sampled: 5000, numeric: { count: 5000, sum: 10, mean: 0.002 } },
    { name: "city", sampled: 5000, numeric: null },
  ];
  assert.equal(lineFor(columns, "amount")?.column, "amount");
  assert.equal(lineFor(columns, "city"), null);
  assert.equal(lineFor(columns, undefined), null);
  assert.equal(lineFor([{ name: "x", sampled: 10, numeric: { count: 0, sum: 0, mean: 0 } }], "x"), null);
});
