// Autofit: widths grow with the window, never shrink, and fall back to a minimum.
import test from "node:test";
import assert from "node:assert/strict";
import { grew, widen, widthsFor, windowWidths } from "../src/lib/autofit.ts";

test("a wide cell in the window widens only that column", () => {
  const columns = ["a", "b"];
  const rows = [["x", "a very long value that needs room"]];
  const measured = windowWidths(columns, rows, [80, 80]);
  assert.ok(measured[1] > 80);
  assert.ok(measured[1] <= 320, "clamped at the maximum");
});

test("widen keeps the largest width seen so far", () => {
  let memory = widen({}, ["a"], [140]);
  assert.deepEqual(widthsFor(["a"], memory), [140]);
  memory = widen(memory, ["a"], [100]);
  assert.deepEqual(widthsFor(["a"], memory), [140], "shrink is ignored");
  assert.equal(grew(memory, widen(memory, ["a"], [100])), false);
});

test("unseen columns fall back to the minimum", () => {
  assert.deepEqual(widthsFor(["a", "b"], { a: 160 }), [160, 80]);
});
