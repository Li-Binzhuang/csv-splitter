// The cue that says a wide sheet continues past the edge.
import test from "node:test";
import assert from "node:assert/strict";
import { overflowEdges, overflowHint, verticalCue, OVERFLOW_SLACK } from "../src/lib/scrollcue.ts";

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

test("a panel that fits says nothing", () => {
  const cue = verticalCue(0, 500, 480);
  assert.equal(cue.below, false);
  assert.equal(cue.hint, "");
});

test("more content below is described in screenfuls", () => {
  const cue = verticalCue(0, 500, 1500);
  assert.equal(cue.below, true);
  assert.equal(cue.above, false);
  assert.match(cue.hint, /下方还有约 2 屏/);
});

test("near the end it stops counting screens and just says there is a little left", () => {
  const cue = verticalCue(760, 500, 1300);
  assert.equal(cue.below, true);
  assert.match(cue.hint, /下方还有一点内容/);
});

test("scrolled to the bottom, nothing is hidden", () => {
  const cue = verticalCue(1000, 500, 1500);
  assert.equal(cue.below, false);
  assert.equal(cue.above, true);
  assert.match(cue.hint, /上方还有内容/);
});

test("a zero-height or broken scroll box is not a cue", () => {
  assert.equal(verticalCue(0, 0, 1000).hint, "");
  assert.equal(verticalCue(Number.NaN, 500, 1000).below, false);
});

test("a table wider than its box says how much is hidden", async () => {
  const { sideScrollHint } = await import("../src/lib/scrollcue.ts");
  // 933px table in a 399px box: 534px hidden to the right, nothing to the left yet.
  const right = sideScrollHint(0, 399, 933);
  assert.match(right, /向右滚动/);
  assert.match(right, /534/);
  // Scrolled to the end: only the left edge hides anything.
  assert.match(sideScrollHint(534, 399, 933), /向左滚动/);
  // Fits: no sentence at all.
  assert.equal(sideScrollHint(0, 400, 400), "");
});
