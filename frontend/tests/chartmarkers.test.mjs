// Line markers: one per point, radius and summary.
import test from "node:test";
import assert from "node:assert/strict";
import { markerCount, markerRadius, markerSummary } from "../src/lib/chartmarkers.ts";

test("line markers count equals points", () => {
  assert.equal(markerCount([1, 2, 0, 4]), 4);
  assert.equal(markerCount([]), 0);
  assert.equal(markerRadius(5), 2.5);
  assert.equal(markerRadius(30), 1.8);
  assert.equal(markerSummary(2, 4), "2 条线 · 每线 4 点");
});
