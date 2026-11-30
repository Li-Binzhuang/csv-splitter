// Overview filters: empties, numeric kinds and combined filtering.
import test from "node:test";
import assert from "node:assert/strict";
import {
  activeFilters,
  applyOverviewFilter,
  filterLabel,
  isNumericKind,
  LOW_DISTINCT_MAX,
  MOSTLY_EMPTY_SHARE,
  NO_FILTER,
} from "../src/lib/overviewfilter.ts";

const rows = [
  { name: "id", kind: "number", empty: 0, distinct: 5000, sampled: 5000 },
  { name: "city", kind: "text", empty: 12, distinct: 8, sampled: 5000 },
  { name: "amount", kind: "number", empty: 0, distinct: 4800, sampled: 5000 },
  { name: "note", kind: "text", empty: 4000, distinct: 900, sampled: 5000 },
  { name: "shop", kind: "text", empty: 0, distinct: 1, sampled: 5000 },
];

test("empty-only keeps columns that actually have gaps", () => {
  const kept = applyOverviewFilter(rows, { emptyOnly: true, numericOnly: false });
  assert.deepEqual(kept.map((row) => row.name), ["city", "note"]);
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
  assert.deepEqual(applyOverviewFilter(rows, NO_FILTER).length, 5);
  assert.equal(activeFilters({ emptyOnly: true, numericOnly: true }), 2);
  assert.equal(filterLabel({ emptyOnly: false, numericOnly: false }), "全部列");
  assert.equal(filterLabel({ emptyOnly: true, numericOnly: true }), "有空值 · 数值列");
});

test("low-distinct keeps columns with few distinct values and stacks with chips", () => {
  const kept = applyOverviewFilter(rows, { emptyOnly: false, numericOnly: false, lowDistinct: true });
  assert.deepEqual(kept.map((row) => row.name), ["city", "shop"]);
  assert.equal(LOW_DISTINCT_MAX, 10);
  assert.equal(activeFilters({ emptyOnly: true, numericOnly: true, lowDistinct: true }), 3);
  assert.equal(filterLabel({ emptyOnly: false, numericOnly: false, lowDistinct: true }), "低唯一");
});

test("high-distinct is the complement of low-distinct", () => {
  const kept = applyOverviewFilter(rows, { emptyOnly: false, numericOnly: false, highDistinct: true });
  assert.deepEqual(kept.map((row) => row.name), ["id", "amount", "note"]);
  assert.equal(filterLabel({ emptyOnly: false, numericOnly: false, highDistinct: true }), "高唯一");
  assert.equal(activeFilters({ emptyOnly: false, numericOnly: false, lowDistinct: true, highDistinct: false }), 1);
  assert.equal(
    applyOverviewFilter(rows, { emptyOnly: false, numericOnly: false, lowDistinct: true, highDistinct: true }).length,
    0,
    "both together match nothing",
  );
});

test("mostly-empty keeps columns at or above half empties", () => {
  const kept = applyOverviewFilter(rows, {
    emptyOnly: false,
    numericOnly: false,
    mostlyEmpty: true,
  });
  assert.deepEqual(kept.map((row) => row.name), ["note"]);
  assert.equal(MOSTLY_EMPTY_SHARE, 0.5);
  assert.equal(
    filterLabel({ emptyOnly: false, numericOnly: false, mostlyEmpty: true }),
    "几乎为空",
  );
});

test("constant keeps columns with exactly one distinct value", () => {
  const kept = applyOverviewFilter(rows, {
    emptyOnly: false,
    numericOnly: false,
    constant: true,
  });
  assert.deepEqual(kept.map((row) => row.name), ["shop"]);
  assert.equal(filterLabel({ emptyOnly: false, numericOnly: false, constant: true }), "常量列");
});

test("duplicate columns keep distinct below the sample", () => {
  const kept = applyOverviewFilter(rows, {
    emptyOnly: false,
    numericOnly: false,
    hasDuplicates: true,
  });
  assert.deepEqual(kept.map((row) => row.name), ["city", "amount", "note", "shop"]);
  assert.equal(
    filterLabel({ emptyOnly: false, numericOnly: false, hasDuplicates: true }),
    "有重复值",
  );
});
