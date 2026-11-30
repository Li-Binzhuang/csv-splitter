// Timeline: order groups by date, sum counts, size markers.
import test from "node:test";
import assert from "node:assert/strict";
import { timelinePoints, timelineSpan, timelineTotal, timelineWidth } from "../src/lib/timeline.ts";

test("points sort by date and counts sum to rows", () => {
  const points = timelinePoints([
    ["2026-03-10", "4"],
    ["2026-01-02", "3"],
    ["2026-02-01", "5"],
    ["", "2"],
    ["comma", "1"],
  ]);
  assert.deepEqual(points.map((p) => p.date), ["2026-01-02", "2026-02-01", "2026-03-10"]);
  assert.equal(timelineTotal(points), 12);
  assert.equal(timelineSpan(points), "2026-01-02 → 2026-03-10 · 3 组");
  assert.equal(timelineWidth(0, 5), 6);
  assert.equal(timelineWidth(5, 5), 42);
});
