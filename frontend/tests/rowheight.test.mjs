// Manual row height: clamping, drag math and one height per sheet.
import test from "node:test";
import assert from "node:assert/strict";
import {
  clampRowHeight,
  clearStoredHeight,
  dragRowHeight,
  setStoredHeight,
} from "../src/lib/rowheight.ts";

test("row heights stay inside the readable range", () => {
  assert.equal(clampRowHeight(5), 18);
  assert.equal(clampRowHeight(120), 80);
  assert.equal(clampRowHeight(33.4), 33);
  assert.equal(clampRowHeight(null), null);
  assert.equal(clampRowHeight(Number.NaN), null);
});

test("drag moves the height and clamps both ends", () => {
  assert.equal(dragRowHeight(24, 10), 34);
  assert.equal(dragRowHeight(24, -40), 18);
  assert.equal(dragRowHeight(70, 30), 80);
});

test("one height per sheet, reset removes it", () => {
  const store = setStoredHeight({}, "big.csv", 44);
  assert.equal(store["big.csv"], 44);
  assert.equal(clearStoredHeight(store, "big.csv")["big.csv"], undefined);
});
