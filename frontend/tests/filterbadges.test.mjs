// Filter chips badges: text, coverage count and null filtering.
import test from "node:test";
import assert from "node:assert/strict";
import { badgeCount, badgeText, countsFromPairs } from "../src/lib/filterbadges.ts";

test("one badge per chip with backend counts", () => {
  assert.equal(badgeText({}, "city=Puebla"), "…");
  assert.equal(badgeText({ "city=Puebla": 4038 }, "city=Puebla"), "4,038");
  const counts = countsFromPairs([["a", 1], ["b", null], ["c", 2]]);
  assert.deepEqual(counts, { a: 1, c: 2 });
  assert.equal(badgeCount(counts, ["a", "b", "c"]), 2);
});
