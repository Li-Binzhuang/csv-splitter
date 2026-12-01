// Size reset confirmation: two items and copy.
import test from "node:test";
import assert from "node:assert/strict";
import { SIZE_RESET_ITEMS, sizeResetConfirm, sizeResetDone, sizeResetSummary } from "../src/lib/sizeconfirm.ts";

test("size reset names both settings", () => {
  assert.equal(SIZE_RESET_ITEMS.length, 2);
  assert.deepEqual(SIZE_RESET_ITEMS, ["列宽回到自适应", "行高回到自动"]);
  assert.equal(sizeResetSummary(), "将重置 2 项尺寸设置");
  assert.match(sizeResetConfirm(), /undo 历史不受影响/);
  assert.equal(sizeResetDone(), "已重置 2 项尺寸设置");
});
