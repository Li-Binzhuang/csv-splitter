// Cell status: three fields and address formatting.
import test from "node:test";
import assert from "node:assert/strict";
import { cellStatus, statusFields, statusLine } from "../src/lib/cellstatus.ts";

test("selected-cell status has exactly three fields", () => {
  const status = cellStatus(2, 1, "120", "number");
  assert.equal(status.address, "B3");
  assert.deepEqual(statusFields(status), ["B3", "120", "number"]);
  assert.equal(statusFields(status).length, 3);
  assert.equal(cellStatus(0, 0, "", "").value, "（空）");
  assert.equal(cellStatus(0, 0, "", "").type, "text");
  assert.equal(statusLine(null), "未选择单元格");
  assert.equal(statusLine(status), "B3 · 120 · number");
});
