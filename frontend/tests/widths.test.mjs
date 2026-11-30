// Column width estimation: header floor, sample growth, clamps, sticky offsets.
import test from "node:test";
import assert from "node:assert/strict";
import {
  MAX_COLUMN_WIDTH,
  MIN_COLUMN_WIDTH,
  columnWidths,
  estimateWidth,
  leftOffsets,
} from "../src/lib/widths.ts";

test("a short header still gets the minimum width", () => {
  assert.equal(estimateWidth("id", ["1", "2"]), MIN_COLUMN_WIDTH);
});

test("longer content widens the column, clamped at the max", () => {
  const wide = estimateWidth("city", ["berlin", "a-very-long-free-text-value-that-keeps-going"]);
  assert.ok(wide > MIN_COLUMN_WIDTH);
  assert.ok(wide <= MAX_COLUMN_WIDTH);
  assert.equal(estimateWidth("x", ["y".repeat(200)]), MAX_COLUMN_WIDTH);
});

test("columns are measured independently", () => {
  const widths = columnWidths(
    ["id", "city"],
    [["1", "berlin-district-mitte"], ["2", "paris"]],
  );
  assert.equal(widths.length, 2);
  assert.equal(widths[0], MIN_COLUMN_WIDTH);
  assert.ok(widths[1] > widths[0]);
});

test("sticky offsets accumulate from the row-number width", () => {
  assert.deepEqual(leftOffsets([100, 120, 80], 56), [56, 156, 276]);
  assert.deepEqual(leftOffsets([], 56), []);
});
