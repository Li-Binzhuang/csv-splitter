// View memory: per-sheet filter/sort, removal and empty detection.
import test from "node:test";
import assert from "node:assert/strict";
import { clearView, isEmptyView, setView, viewFor } from "../src/lib/viewstate.ts";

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
