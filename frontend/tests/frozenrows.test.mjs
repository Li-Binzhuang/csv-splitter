// Frozen rows: the split between sticky rows and the scrolling window.
import test from "node:test";
import assert from "node:assert/strict";
import { clampFrozenRows, frozenLabel, frozenTop, rowSplit } from "../src/lib/frozenrows.ts";

test("frozen counts are clamped to the sheet and the cap", () => {
  assert.equal(clampFrozenRows(0, 100), 0);
  assert.equal(clampFrozenRows(-2, 100), 0);
  assert.equal(clampFrozenRows(5, 3), 3);
  assert.equal(clampFrozenRows(50, 100), 5);
  assert.equal(clampFrozenRows(2.9, 100), 2);
});

test("the window starts after the frozen rows and never overlaps them", () => {
  assert.deepEqual(rowSplit(10, 40, 3), { frozenTo: 3, scrollFrom: 10, scrollTo: 40 });
  assert.deepEqual(rowSplit(0, 40, 3), { frozenTo: 3, scrollFrom: 3, scrollTo: 40 });
  assert.deepEqual(rowSplit(0, 2, 3), { frozenTo: 2, scrollFrom: 2, scrollTo: 2 });
});

test("frozen rows stack under the header", () => {
  assert.equal(frozenTop(28, 0, 24), 28);
  assert.equal(frozenTop(28, 2, 24), 76);
  assert.equal(frozenLabel(0), "none");
  assert.equal(frozenLabel(2), "2 row(s)");
});
