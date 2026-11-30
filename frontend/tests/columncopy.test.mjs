// Column copy: name and the clauses that belong to that column.
import test from "node:test";
import assert from "node:assert/strict";
import { clausesForColumn, clausesWithoutColumn, columnFilterText, columnNameText, copyHint, withoutColumn } from "../src/lib/columncopy.ts";

test("only the column's own clauses are collected", () => {
  const where = "city=Puebla | amount>=500 | city!=CDMX";
  assert.deepEqual(clausesForColumn(where, "city"), ["city=Puebla", "city!=CDMX"]);
  assert.deepEqual(clausesForColumn(where, "amount"), ["amount>=500"]);
  assert.deepEqual(clausesForColumn(where, "qty"), []);
});

test("copy text is the raw clauses, joined the way the backend reads them", () => {
  assert.equal(columnFilterText("city=Puebla | amount>=500", "city"), "city=Puebla");
  assert.equal(columnFilterText("city empty", "city"), "city empty");
  assert.equal(columnNameText("  city "), "city");
});

test("the hint tells whether the column is filtered", () => {
  assert.equal(copyHint("city=Puebla | amount>=500", "city"), "1 条筛选条件");
  assert.equal(copyHint("city=Puebla", "amount"), "本列当前无筛选");
});

test("clearing one column keeps every other condition", () => {
  const where = "city=Puebla | amount>=500 | city!=CDMX";
  assert.equal(withoutColumn(where, "city"), "amount>=500");
  assert.equal(withoutColumn(where, "qty"), "city=Puebla | amount>=500 | city!=CDMX");
  assert.deepEqual(clausesWithoutColumn(["city=Puebla", "amount>=500"], "city"), ["amount>=500"]);
});
