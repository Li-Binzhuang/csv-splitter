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

test("the measured row height wins over the configured one", async () => {
  const { effectiveRowHeight, rowOffset } = await import("../src/lib/density.ts");
  assert.equal(effectiveRowHeight(25, 24.5), 24.5);
  assert.equal(effectiveRowHeight(25, 0), 25);
  assert.equal(effectiveRowHeight(25, Number.NaN), 25);
  assert.equal(effectiveRowHeight(0, 24.5), 24.5);
  assert.equal(effectiveRowHeight(0, 0), 1);
  assert.equal(rowOffset(199, 24.5), 4876);
  assert.equal(rowOffset(-3, 24.5), 0);
  assert.equal(rowOffset(3, 0), 3);
});
