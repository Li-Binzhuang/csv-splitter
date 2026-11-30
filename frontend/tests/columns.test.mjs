// Column visibility: toggling, the always-one-visible guard, and persistence.
import test from "node:test";
import assert from "node:assert/strict";
import {
  hiddenFor,
  setHiddenFor,
  toggleHidden,
  toggleVisible,
  visibleColumns,
} from "../src/lib/columns.ts";

test("hiding removes a column, showing adds it back", () => {
  assert.deepEqual(toggleHidden([], "city"), ["city"]);
  assert.deepEqual(toggleHidden(["city"], "city"), []);
});

test("visible columns keep the backend order", () => {
  assert.deepEqual(visibleColumns(["id", "city", "amount"], ["city"]), ["id", "amount"]);
  assert.deepEqual(visibleColumns(["id"], ["gone"]), ["id"], "unknown names are ignored");
});

test("the last visible column cannot be hidden", () => {
  // city is already hidden, so id is the only visible column: hiding it is refused.
  assert.deepEqual(toggleVisible(["id", "city"], ["city"], "id"), ["city"]);
  // With two visible columns the toggle goes through.
  assert.deepEqual(toggleVisible(["id", "city"], [], "city"), ["city"]);
});

test("per-file maps store only string lists", () => {
  const map = setHiddenFor({}, "a.csv", ["city"]);
  assert.deepEqual(hiddenFor(map, "a.csv"), ["city"]);
  assert.deepEqual(hiddenFor(map, "b.csv"), []);
  assert.equal(map["a.csv"].length, 1);
});
