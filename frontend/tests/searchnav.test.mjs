// Search navigation: wrap-around stepping and the k / N label.
import test from "node:test";
import assert from "node:assert/strict";
import { hitLabel, hitPosition, nextHit, prevHit } from "../src/lib/searchnav.ts";

const hits = [2, 7, 11];

test("stepping wraps in both directions", () => {
  assert.equal(nextHit(hits, 2), 7);
  assert.equal(nextHit(hits, 11), 2);
  assert.equal(prevHit(hits, 2), 11);
  assert.equal(prevHit(hits, 7), 2);
});

test("a row between hits moves to the nearest hit in that direction", () => {
  assert.equal(nextHit(hits, 4), 7);
  assert.equal(prevHit(hits, 4), 2);
  assert.equal(nextHit(hits, null), 2);
  assert.equal(prevHit(hits, null), 11);
});

test("empty hit sets never step", () => {
  assert.equal(nextHit([], 3), null);
  assert.equal(prevHit([], null), null);
});

test("the position label counts from one", () => {
  assert.equal(hitLabel(hitPosition(hits, 7)), "2 / 3");
  assert.equal(hitLabel(hitPosition(hits, 4)), "— / 3");
  assert.equal(hitLabel(hitPosition([], null)), "no hits");
});
