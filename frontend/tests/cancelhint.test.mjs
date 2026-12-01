// Cancel feedback: message and cancel counter.
import test from "node:test";
import assert from "node:assert/strict";
import { bumpCancel, cancelNotice, cancelSummary } from "../src/lib/cancelhint.ts";

test("cancel feedback counts every escaped edit", () => {
  assert.equal(cancelNotice(), "已取消编辑，未写入任何内容");
  assert.equal(bumpCancel(0), 1);
  assert.equal(bumpCancel(2), 3);
  assert.equal(cancelSummary(3), "已取消 3 次编辑");
  assert.equal(cancelSummary(0), "未取消过编辑");
});
