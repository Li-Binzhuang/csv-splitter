// Overview sorting: toggle, comparators and header markers.
import test from "node:test";
import assert from "node:assert/strict";
import { nextSort, sortMarker, sortRows, uniqueRate, uniqueRateText } from "../src/lib/overviewsort.ts";

const rows = [
  { name: "city", empty: 12, distinct: 4, sampled: 5000 },
  { name: "amount", empty: 0, distinct: 4800, sampled: 5000 },
  { name: "id", empty: 0, distinct: 5000, sampled: 5000 },
];

test("clicking the same key flips direction, a new key starts ascending", () => {
  assert.deepEqual(nextSort(null, "empty"), { key: "empty", direction: "asc" });
  assert.deepEqual(nextSort({ key: "empty", direction: "asc" }, "empty"), { key: "empty", direction: "desc" });
  assert.deepEqual(nextSort({ key: "empty", direction: "desc" }, "distinct"), { key: "distinct", direction: "asc" });
});

test("numeric keys sort by value and names alphabetically", () => {
  assert.deepEqual(sortRows(rows, { key: "empty", direction: "desc" }).map((r) => r.name), ["city", "amount", "id"]);
  assert.deepEqual(sortRows(rows, { key: "name", direction: "asc" }).map((r) => r.name), ["amount", "city", "id"]);
  assert.deepEqual(sortRows(rows, null).map((r) => r.name), ["city", "amount", "id"]);
});

test("only the active key shows a marker", () => {
  assert.equal(sortMarker({ key: "distinct", direction: "desc" }, "distinct"), " ▼");
  assert.equal(sortMarker({ key: "distinct", direction: "asc" }, "empty"), "");
});

test("empty rate sorts by share, not raw count", () => {
  const rows = [
    { name: "a", empty: 100, distinct: 2, sampled: 10000 },
    { name: "b", empty: 10, distinct: 2, sampled: 100 },
    { name: "c", empty: 0, distinct: 2, sampled: 100 },
  ];
  assert.deepEqual(
    sortRows(rows, { key: "emptyRate", direction: "desc" }).map((row) => row.name),
    ["b", "a", "c"],
  );
  assert.equal(sortMarker({ key: "emptyRate", direction: "asc" }, "emptyRate"), " ▲");
});

test("unique rate sorts by share and renders a percentage", () => {
  const rows = [
    { name: "wide", empty: 0, distinct: 1000, sampled: 1000 },
    { name: "narrow", empty: 0, distinct: 5, sampled: 1000 },
    { name: "none", empty: 0, distinct: 0, sampled: 0 },
  ];
  assert.deepEqual(
    sortRows(rows, { key: "uniqueRate", direction: "desc" }).map((row) => row.name),
    ["wide", "narrow", "none"],
  );
  assert.equal(uniqueRateText(rows[0]), "100.00%");
  assert.equal(uniqueRateText(rows[2]), "—");
  assert.equal(uniqueRate(rows[2]), null);
});
