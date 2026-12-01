// The cue that says a wide sheet continues past the edge.
import test from "node:test";
import assert from "node:assert/strict";
import { overflowEdges, overflowHint, OVERFLOW_SLACK } from "../src/lib/scrollcue.ts";

test("edges report what is hidden, with slack at both ends", () => {
  assert.deepEqual(overflowEdges(0, 500, 1200), { left: false, right: true });
  assert.deepEqual(overflowEdges(700, 500, 1200), { left: true, right: false });
  assert.deepEqual(overflowEdges(350, 500, 1200), { left: true, right: true });
  // a sheet that fits shows nothing
  assert.deepEqual(overflowEdges(0, 500, 500), { left: false, right: false });
  // one pixel of rounding is not "more content"
  assert.deepEqual(overflowEdges(0, 500, 501), { left: false, right: false });
  assert.deepEqual(overflowEdges(0, 500, 500 + OVERFLOW_SLACK), { left: false, right: false });
});

test("a scrolled position past the end is clamped, not inverted", () => {
  assert.deepEqual(overflowEdges(5000, 500, 1200), { left: true, right: false });
  assert.deepEqual(overflowEdges(-50, 500, 1200), { left: false, right: true });
  assert.deepEqual(overflowEdges(Number.NaN, 500, 1200), { left: false, right: false });
});

test("the hint says which way to look", () => {
  assert.equal(overflowHint({ left: false, right: false }), "");
  assert.match(overflowHint({ left: false, right: true }), /右侧还有更多列/);
  assert.match(overflowHint({ left: true, right: false }), /左侧还有更多列/);
  assert.match(overflowHint({ left: true, right: true }), /左右都还有内容/);
});
