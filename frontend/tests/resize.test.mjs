// Manual column widths: clamping, drag math and per-sheet storage.
import test from "node:test";
import assert from "node:assert/strict";
import {
  clampWidth,
  clearStoredWidth,
  dragWidth,
  isWidthLocked,
  lockWidth,
  setStoredWidth,
  storedWidths,
} from "../src/lib/resize.ts";

test("widths stay inside the grid range", () => {
  assert.equal(clampWidth(10), 80);
  assert.equal(clampWidth(999), 320);
  assert.equal(clampWidth(141.6), 142);
  assert.equal(clampWidth(Number.NaN), 80);
});

test("drag adds the delta and clamps at both ends", () => {
  assert.equal(dragWidth(120, 30), 150);
  assert.equal(dragWidth(120, -50), 80);
  assert.equal(dragWidth(300, 40), 320);
});

test("widths are stored per sheet and cleared per column", () => {
  let store = setStoredWidth({}, "big.csv", "amount", 200);
  assert.deepEqual(storedWidths(store, "big.csv"), { amount: 200 });
  assert.deepEqual(storedWidths(store, "orders.csv"), {});
  store = clearStoredWidth(store, "big.csv", "amount");
  assert.deepEqual(storedWidths(store, "big.csv"), {});
});

test("locking freezes a width and reports that it is locked", () => {
  const locked = lockWidth({}, "big.csv", "city", 161.4);
  assert.equal(locked.width, 161);
  assert.deepEqual(storedWidths(locked.store, "big.csv"), { city: 161 });
  assert.equal(isWidthLocked(locked.store, "big.csv", "city"), true);
  assert.equal(isWidthLocked(locked.store, "big.csv", "amount"), false);
  assert.equal(isWidthLocked(clearStoredWidth(locked.store, "big.csv", "city"), "big.csv", "city"), false);
});
