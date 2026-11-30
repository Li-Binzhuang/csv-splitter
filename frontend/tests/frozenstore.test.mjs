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
