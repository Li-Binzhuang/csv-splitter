// Selection range: inclusive rows/cols and two fields.
import test from "node:test";
import assert from "node:assert/strict";
import { isMultiCell, rangeFields, rangeLabel, rangeShape } from "../src/lib/selectionrange.ts";

test("selection range has two fields", () => {
  assert.deepEqual(rangeShape({ row: 0, col: 0 }, { row: 2, col: 1 }), { rows: 3, cols: 2 });
  assert.deepEqual(rangeFields(rangeShape({ row: 0, col: 0 }, { row: 2, col: 1 })), ["3 行", "2 列"]);
  assert.equal(rangeFields(rangeShape(null, null)).length, 2);
  assert.deepEqual(rangeShape({ row: 4, col: 4 }, null), { rows: 1, cols: 1 });
  assert.equal(rangeLabel(rangeShape({ row: 0, col: 0 }, { row: 2, col: 1 })), "选区 3×2");
  assert.equal(isMultiCell(rangeShape({ row: 1, col: 1 }, { row: 1, col: 1 })), false);
});
