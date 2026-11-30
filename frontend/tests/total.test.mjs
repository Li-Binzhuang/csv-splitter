// Exact matched totals: a lower bound is replaced only by a real count.
import test from "node:test";
import assert from "node:assert/strict";
import { resolveTotal } from "../src/lib/total.ts";

test("an exact window total is used as-is", () => {
  assert.deepEqual(resolveTotal({ total: 42, totalExact: true }, null), { total: 42, exact: true });
  assert.deepEqual(resolveTotal({ total: 42 }, 42), { total: 42, exact: true });
});

test("a lower bound is replaced by the counted number", () => {
  assert.deepEqual(resolveTotal({ total: 200000, totalExact: false }, 625000), {
    total: 625000,
    exact: true,
  });
});

test("without a count the lower bound stays a lower bound", () => {
  assert.deepEqual(resolveTotal({ total: 200000, totalExact: false }, undefined), {
    total: 200000,
    exact: false,
  });
  assert.deepEqual(resolveTotal({ total: 200000, totalExact: false }, 1000), {
    total: 200000,
    exact: false,
  }, "a smaller count cannot explain a larger prefix");
});
