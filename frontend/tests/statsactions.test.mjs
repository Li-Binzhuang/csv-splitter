// Column-overview shortcuts: empty filter availability and order clause.
import test from "node:test";
import assert from "node:assert/strict";
import { emptyClause } from "../src/lib/columnmenu.ts";
import {
  canFilterEmpty,
  emptyActionLabel,
  emptyOpFor,
  sortOpFor,
} from "../src/lib/statsactions.ts";

test("a column without empties cannot be filtered to empties", () => {
  assert.equal(canFilterEmpty({ name: "id", empty: 0, exact: true }), false);
  assert.equal(emptyActionLabel({ name: "id", empty: 0, exact: true }), "无空值");
  assert.equal(emptyOpFor({ name: "id", empty: 0, exact: true }), null);
});

test("sampled and exact empty counts are labelled differently", () => {
  assert.equal(emptyActionLabel({ name: "city", empty: 12, exact: false }), "筛空值（≈12）");
  assert.equal(emptyActionLabel({ name: "city", empty: 12, exact: true }), "筛空值（12）");
});

test("the empty button yields the same clause the filter menu builds", () => {
  const row = { name: "city", empty: 3, exact: false };
  assert.equal(emptyOpFor(row), emptyClause("city"));
  assert.equal(sortOpFor("amount"), "amount:asc");
});
