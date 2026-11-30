// Density: two row heights, persisted, and the scroll offset follows the mode.
import test from "node:test";
import assert from "node:assert/strict";
import { normalizeDensity, rowHeightFor, scrollOffsetFor } from "../src/lib/density.ts";

test("only compact is special; everything else is comfortable", () => {
  assert.equal(normalizeDensity("compact"), "compact");
  assert.equal(normalizeDensity("Comfortable"), "comfortable");
  assert.equal(normalizeDensity(null), "comfortable");
});

test("row heights are the documented pair", () => {
  assert.equal(rowHeightFor("comfortable"), 24);
  assert.equal(rowHeightFor("compact"), 18);
});

test("the scroll offset shrinks with compact rows", () => {
  assert.equal(scrollOffsetFor(100, "comfortable"), 2400);
  assert.equal(scrollOffsetFor(100, "compact"), 1800);
  assert.equal(scrollOffsetFor(-5, "compact"), 0);
});
