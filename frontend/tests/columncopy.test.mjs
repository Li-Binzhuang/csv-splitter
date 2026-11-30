// Column copy: name and the clauses that belong to that column.
import test from "node:test";
import assert from "node:assert/strict";
import { clausesForColumn, columnFilterText, columnNameText, copyHint } from "../src/lib/columncopy.ts";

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
