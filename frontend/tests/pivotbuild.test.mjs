// Pivot builder strings: rows/cols/values composition without typed syntax.
import test from "node:test";
import assert from "node:assert/strict";
import {
  addRowField,
  addValue,
  aggSpec,
  pivotBrief,
  removeRowField,
  removeValue,
} from "../src/lib/pivotbuild.ts";

test("value fields become column:op pairs", () => {
  assert.equal(
    aggSpec([
      { column: "amount", op: "sum" },
      { column: "qty", op: "mean" },
    ]),
    "amount:sum,qty:mean",
  );
  assert.equal(aggSpec([]), "");
});

test("adding a column replaces its op instead of duplicating it", () => {
  let values = addValue([], "amount", "sum");
  values = addValue(values, "amount", "mean");
  assert.deepEqual(values, [{ column: "amount", op: "mean" }]);
  assert.deepEqual(removeValue(values, "amount"), []);
});

test("row fields stay unique and ordered", () => {
  let rows = addRowField([], "city");
  rows = addRowField(rows, "cust_no");
  rows = addRowField(rows, "city");
  assert.deepEqual(rows, ["city", "cust_no"]);
  assert.deepEqual(removeRowField(rows, "city"), ["cust_no"]);
});

test("the brief is human-readable, never a wire expression", () => {
  assert.equal(pivotBrief(["city"], "qty", [{ column: "amount", op: "sum" }]),
    "rows=city · cols=qty · values=sum(amount)");
  assert.equal(pivotBrief([], "", []), "rows=— · values=—");
});
