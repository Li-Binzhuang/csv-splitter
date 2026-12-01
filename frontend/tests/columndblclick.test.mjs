// Double-click fit: one hint per operated column and sample cap.
import test from "node:test";
import assert from "node:assert/strict";
import { columnFitCount, columnFitHint, fitSample } from "../src/lib/columndblclick.ts";

test("double-click fit names one column", () => {
  assert.equal(columnFitHint("city", 120.4), "city 已自适应 · 120px");
  assert.equal(columnFitCount(["city"]), 1);
  assert.equal(fitSample(0), 1);
  assert.equal(fitSample(500), 200);
});
