// Frozen columns: a leading run is pinned, everything else scrolls.
import test from "node:test";
import assert from "node:assert/strict";
import { COLUMN_WIDTH, ROW_NUMBER_WIDTH, frozenLayout, frozenLeft, pinLabel, togglePin } from "../src/lib/frozen.ts";

test("a leading run is pinned and the rest scrolls", () => {
  const layout = frozenLayout(["id", "city", "amount", "region"], ["id", "city"]);
  assert.deepEqual(layout.frozen, ["id", "city"]);
  assert.deepEqual(layout.scrolling, ["amount", "region"]);
});

test("a non-prefix freeze stops at the first unfrozen column", () => {
  const layout = frozenLayout(["id", "city", "amount"], ["amount"]);
  assert.deepEqual(layout.frozen, [], "only a leading prefix can stay pinned");
  assert.deepEqual(layout.scrolling, ["id", "city", "amount"]);
});

test("missing or empty frozen keeps every column scrolling", () => {
  assert.deepEqual(frozenLayout(["a", "b"], undefined), { frozen: [], scrolling: ["a", "b"] });
  assert.deepEqual(frozenLayout(["a", "b"], []), { frozen: [], scrolling: ["a", "b"] });
});

test("offsets start after the row-number column", () => {
  assert.equal(frozenLeft(0), ROW_NUMBER_WIDTH);
  assert.equal(frozenLeft(2), ROW_NUMBER_WIDTH + 2 * COLUMN_WIDTH);
});

test("pin toggles a contiguous prefix", () => {
  const columns = ["id", "name", "city", "amount"];
  assert.deepEqual(togglePin(columns, [], "city"), ["id", "name", "city"]);
  assert.deepEqual(togglePin(columns, ["id", "name", "city"], "name"), ["id"]);
  assert.deepEqual(togglePin(columns, ["id"], "city"), ["id", "name", "city"]);
  assert.deepEqual(togglePin(columns, ["id", "name"], "id"), []);
  assert.deepEqual(pinLabel(columns, ["id"], "city"), "pin through city");
  assert.deepEqual(pinLabel(columns, ["id", "name"], "name"), "unpin through name");
});
