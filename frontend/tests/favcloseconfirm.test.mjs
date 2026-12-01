// Close confirmation while an import preview is awaiting confirmation.
import test from "node:test";
import assert from "node:assert/strict";
import { closeConfirmCount, closePrompt, needsCloseConfirm } from "../src/lib/favcloseconfirm.ts";

test("pending import requires close confirmation", () => {
  assert.equal(needsCloseConfirm(2), true);
  assert.equal(needsCloseConfirm(0), false);
  assert.equal(closePrompt(2), "还有 2 条收藏待确认导入，确定关闭？");
  assert.equal(closeConfirmCount(2), 1);
  assert.equal(closeConfirmCount(0), 0);
});
