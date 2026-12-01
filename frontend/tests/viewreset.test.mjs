// View reset: item list and summaries.
import test from "node:test";
import assert from "node:assert/strict";
import { resetConfirm, resetSummary, VIEW_RESET_ITEMS } from "../src/lib/viewreset.ts";

test("view reset names five independent settings", () => {
  assert.equal(VIEW_RESET_ITEMS.length, 5);
  assert.deepEqual(
    VIEW_RESET_ITEMS.map((item) => item.key),
    ["filters", "order", "hidden", "widths", "height"],
  );
  assert.equal(resetSummary(), "已重置 5 项视图设置");
  assert.match(resetConfirm(), /数据与 undo 历史不受影响/);
});
