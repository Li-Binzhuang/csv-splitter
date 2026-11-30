// Row selection: toggle, range, sorted export mapping and summary.
import test from "node:test";
import assert from "node:assert/strict";
import { exportSelectionRows, selectedSorted, selectionSummary, toggleRange, toggleRow } from "../src/lib/rowselection.ts";

test("row selection toggles, ranges and maps to fetched rows", () => {
  let set = toggleRow(new Set(), 3);
  set = toggleRow(set, 5);
  assert.deepEqual(selectedSorted(set), [3, 5]);
  set = toggleRow(set, 3);
  assert.deepEqual(selectedSorted(set), [5]);
  set = toggleRange(new Set(), 2, 1);
  assert.deepEqual(selectedSorted(set), [1, 2]);
  const fetched = [["r1"], ["r2"], ["r3"]];
  assert.deepEqual(exportSelectionRows(new Set([1, 3]), 1, fetched), [["r1"], ["r3"]]);
  assert.equal(selectionSummary(new Set()), "未选择行");
  assert.equal(selectionSummary(new Set([1, 2])), "已选 2 行");
});
