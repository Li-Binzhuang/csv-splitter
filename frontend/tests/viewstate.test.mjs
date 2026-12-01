// View memory: per-sheet filter/sort, removal and empty detection.
import test from "node:test";
import assert from "node:assert/strict";
import { clearView, isEmptyView, setView, viewFor, nextViewStore } from "../src/lib/viewstate.ts";

test("a view is stored per sheet and never leaks to another", () => {
  const store = setView({}, "big.csv", { where: "city=Puebla", order: "amount:desc" });
  assert.deepEqual(viewFor(store, "big.csv"), { where: "city=Puebla", order: "amount:desc" });
  assert.equal(viewFor(store, "orders.csv"), null);
});

test("removing a sheet's view leaves the rest alone", () => {
  let store = setView({}, "a.csv", { where: "x=1", order: "" });
  store = setView(store, "b.csv", { where: "", order: "id:asc" });
  store = clearView(store, "a.csv");
  assert.deepEqual(viewFor(store, "b.csv"), { where: "", order: "id:asc" });
  assert.equal(viewFor(store, "a.csv"), null);
});

test("an empty view is recognised so the toolbar can skip a dead filter", () => {
  assert.equal(isEmptyView({ where: " ", order: "" }), true);
  assert.equal(isEmptyView({ where: "x=1", order: "" }), false);
});

test("an empty view is removed, not stored as empty", () => {
  const store = { "a.csv": { where: "city=CDMX", order: "" } };
  const next = nextViewStore(store, "a.csv", { where: "", order: "" });
  assert.equal(next["a.csv"], undefined, "the stale filter must not survive");
  assert.equal(store["a.csv"].where, "city=CDMX", "the input store is not mutated");
});

test("a view with only a sort is still stored", () => {
  const next = nextViewStore({}, "a.csv", { where: "", order: "amount:desc" });
  assert.deepEqual(next["a.csv"], { where: "", order: "amount:desc" });
});

test("clearing one sheet leaves the others alone", () => {
  const store = {
    "a.csv": { where: "city=CDMX", order: "" },
    "b.csv": { where: "qty>2", order: "amount" },
  };
  const next = nextViewStore(store, "a.csv", { where: "", order: "" });
  assert.equal(next["a.csv"], undefined);
  assert.deepEqual(next["b.csv"], { where: "qty>2", order: "amount" });
});

test("reopening a cleared sheet shows the plain table", () => {
  let store = { "a.csv": { where: "city=CDMX", order: "" } };
  store = nextViewStore(store, "a.csv", { where: "", order: "" });
  const remembered = viewFor(store, "a.csv");
  assert.equal(remembered, null);
  assert.equal(isEmptyView(remembered ?? { where: "", order: "" }), true);
});
