// Row operations: 1-based wire rows for insert/delete around the selection.
import test from "node:test";
import assert from "node:assert/strict";
import { deleteRowOp, insertAboveOp, insertBelowOp, rowOpsLabel } from "../src/lib/rowops.ts";

test("insert above anchors on the selected row itself", () => {
  assert.equal(insertAboveOp(0), "insert:1:");
  assert.equal(insertAboveOp(41), "insert:42:");
});

test("insert below anchors on the next row and delete removes the selected one", () => {
  assert.equal(insertBelowOp(0), "insert:2:");
  assert.equal(insertBelowOp(41), "insert:43:");
  assert.equal(deleteRowOp(41), "delete:42:1");
  assert.equal(deleteRowOp(41, 0), "delete:42:1", "at least one row");
});

test("labels speak in 1-based rows, in Chinese", () => {
  assert.equal(rowOpsLabel("above", 41), "在第 42 行上方插入空行");
  assert.equal(rowOpsLabel("below", 41), "在第 42 行下方插入空行");
  assert.equal(rowOpsLabel("delete", 41), "删除第 42 行");
  // The words go straight into the notice bar, so no English may leak in.
  for (const kind of ["above", "below", "delete"]) {
    assert.ok(!/[a-z]/i.test(rowOpsLabel(kind, 0)), kind);
  }
});
