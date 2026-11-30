// Search-hit highlighting: 1-based -> 0-based, cap, and window intersection.
import test from "node:test";
import assert from "node:assert/strict";
import { MAX_HIGHLIGHT_HITS, hitIndexes, hitsInWindow, isHit } from "../src/lib/hits.ts";

test("hit numbers convert to zero-based indexes", () => {
  assert.deepEqual(hitIndexes([1, 5, 12]), [0, 4, 11]);
});

test("bad row numbers are dropped instead of producing negative rows", () => {
  assert.deepEqual(hitIndexes([0, -1, 2.5, 3]), [2]);
});

test("the highlight set is capped", () => {
  const many = Array.from({ length: MAX_HIGHLIGHT_HITS + 20 }, (_, i) => i + 1);
  assert.equal(hitIndexes(many).length, MAX_HIGHLIGHT_HITS);
});

test("window intersection only counts rows on screen", () => {
  const hits = hitIndexes([1, 5, 12, 40]);
  assert.deepEqual(hitsInWindow(hits, 0, 10), [0, 4]);
  assert.deepEqual(hitsInWindow(hits, 30, 50), [39], "row 11 is above this window");
  assert.equal(isHit(hits, 4), true);
  assert.equal(isHit(hits, 3), false);
});
