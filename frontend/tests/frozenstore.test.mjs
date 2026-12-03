// Freeze store: prefix, parse/serialise and per-path override.
import test from "node:test";
import assert from "node:assert/strict";
import {
  FROZEN_STORE_V1,
  freezePrefix,
  frozenFor,
  parseFrozenStore,
  setFrozenFor,
} from "../src/lib/frozenstore.ts";

test("freezing takes a leading prefix, including zero and full width", () => {
  assert.deepEqual(freezePrefix(["a", "b", "c", "d"], 2), ["a", "b"]);
  assert.deepEqual(freezePrefix(["a", "b"], 0), []);
  assert.deepEqual(freezePrefix(["a", "b"], 9), ["a", "b"]);
});

test("store round-trips and keeps unknown paths null", () => {
  const store = setFrozenFor(parseFrozenStore(null), "orders.csv", ["id", "city"]);
  const back = parseFrozenStore(JSON.stringify(store));
  assert.deepEqual(frozenFor(back, "orders.csv"), ["id", "city"]);
  assert.equal(frozenFor(back, "big.csv"), null);
  assert.deepEqual(parseFrozenStore("not json"), {});
  assert.equal(FROZEN_STORE_V1, "csvx.frozencolumns.v1");
});

// Frozen rows are a count per sheet, kept separately from the frozen-column list.
test("frozen rows round-trip through their own store", async () => {
  const { frozenRowsFor, parseFrozenRows, setFrozenRowsFor } = await import("../src/lib/frozenstore.ts");
  const store = setFrozenRowsFor({}, "orders.csv", 3);
  const parsed = parseFrozenRows(JSON.stringify(store));
  assert.equal(frozenRowsFor(parsed, "orders.csv"), 3);
  assert.equal(frozenRowsFor(parsed, "big.csv"), null, "别的表不受影响");
});
test("junk in the row store is dropped, not coerced", async () => {
  const { parseFrozenRows } = await import("../src/lib/frozenstore.ts");
  const parsed = parseFrozenRows(JSON.stringify({ a: "3", b: -1, c: 2.7, d: null }));
  assert.deepEqual(parsed, { c: 2 }, "只收非负整数");
});
