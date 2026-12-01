// Hidden restore preview: names, count and labels.
import test from "node:test";
import assert from "node:assert/strict";
import { hiddenPreview, previewSummary, restoreAllLabel } from "../src/lib/hiddenpreview.ts";

test("hidden preview lists one name per hidden column", () => {
  const preview = hiddenPreview(["city", "note"]);
  assert.deepEqual(preview.names, ["city", "note"]);
  assert.equal(preview.count, 2);
  assert.equal(previewSummary(preview), "将恢复 2 列");
  assert.equal(restoreAllLabel(preview), "恢复全部（2 列）");
  assert.equal(previewSummary(hiddenPreview([])), "没有隐藏列");
});
