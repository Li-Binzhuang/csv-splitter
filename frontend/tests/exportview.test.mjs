// Export preview: header, capped body and truncation notice.
import test from "node:test";
import assert from "node:assert/strict";
import { previewLines, previewSummary, previewTruncated } from "../src/lib/exportview.ts";

const rows = [
  { name: "alpha", city: "berlin" },
  { name: "beta", city: "paris" },
  { name: "gamma", city: "rome" },
];

test("lines are header plus tab-separated rows", () => {
  const lines = previewLines(rows, 2);
  assert.deepEqual(lines, ["name\tcity", "alpha\tberlin", "beta\tparis"]);
});

test("summary counts rows, columns and the limit", () => {
  assert.equal(previewSummary(rows, 100), "预览 3 行 · 2 列 · 上限 100 行");
  assert.equal(previewSummary([], 100), "预览 0 行 · 0 列 · 上限 100 行");
});

test("truncation is exact at the limit", () => {
  assert.equal(previewTruncated(rows, 3), true);
  assert.equal(previewTruncated(rows, 4), false);
});
