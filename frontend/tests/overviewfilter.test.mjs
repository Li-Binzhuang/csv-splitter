// Overview filters: empties, numeric kinds and combined filtering.
import test from "node:test";
import assert from "node:assert/strict";
import {
  activeFilters,
  applyOverviewFilter,
  filterLabel,
  isNumericKind,
  NO_FILTER,
} from "../src/lib/overviewfilter.ts";

const rows = [
  { name: "id", kind: "number", empty: 0 },
  { name: "city", kind: "text", empty: 12 },
  { name: "amount", kind: "number", empty: 0 },
  { name: "note", kind: "text", empty: 0 },
];

test("empty-only keeps columns that actually have gaps", () => {
  const kept = applyOverviewFilter(rows, { emptyOnly: true, numericOnly: false });
  assert.deepEqual(kept.map((row) => row.name), ["city"]);
});

test("numeric-only understands the numeric kind family", () => {
  for (const kind of ["number", "numeric", "integer", "float", "NUMBER"]) {
    assert.equal(isNumericKind(kind), true);
  }
  assert.equal(isNumericKind("date"), false);
  assert.deepEqual(
    applyOverviewFilter(rows, { emptyOnly: false, numericOnly: true }).map((row) => row.name),
    ["id", "amount"],
  );
});

test("filters combine and label themselves", () => {
  assert.deepEqual(applyOverviewFilter(rows, NO_FILTER).length, 4);
  assert.equal(activeFilters({ emptyOnly: true, numericOnly: true }), 2);
  assert.equal(filterLabel({ emptyOnly: false, numericOnly: false }), "全部列");
  assert.equal(filterLabel({ emptyOnly: true, numericOnly: true }), "有空值 · 数值列");
});
