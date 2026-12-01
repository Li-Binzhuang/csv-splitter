// Report preview: line count and labels.
import test from "node:test";
import assert from "node:assert/strict";
import { previewLineCount, previewSummary, templatePreviewLabel } from "../src/lib/reportpreview.ts";

test("report preview counts backend lines", () => {
  assert.equal(previewLineCount(""), 0);
  assert.equal(previewLineCount("a\nb\nc"), 3);
  assert.equal(previewLineCount("a\r\nb"), 2);
  assert.equal(previewSummary("", 3), "预览 报表 · 3 行");
  assert.equal(templatePreviewLabel("周报", 5), "模板 周报 预览 5 行");
});
