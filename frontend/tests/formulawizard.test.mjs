// Formula wizard: shapes fill slots and produce the backend's documented grammar.
import test from "node:test";
import assert from "node:assert/strict";
import {
  SHAPES,
  buildFormula,
  columnRef,
  shapeById,
  validColumnName,
} from "../src/lib/formulawizard.ts";

test("column refs are bracketed only when they must be", () => {
  assert.equal(columnRef("amount"), "amount");
  assert.equal(columnRef("unit price"), "[unit price]");
  assert.equal(columnRef("city2"), "[city2]", "a trailing digit would read as a cell");
  assert.equal(columnRef(""), "");
});

test("shapes fill their slots in order", () => {
  assert.equal(buildFormula("multiply", ["amount", "qty"]), "amount * qty");
  assert.equal(buildFormula("round", ["amount", "2"]), "round(amount, 2)");
  assert.equal(buildFormula("concat", ["city", "cust_no"]), "concat(city, cust_no)");
  assert.equal(buildFormula("sum", ["amount"]), "sum(amount)");
});

test("an incomplete slot yields no formula", () => {
  assert.equal(buildFormula("multiply", ["amount", ""]), null);
  assert.equal(buildFormula("nope", ["a"]), null);
  assert.equal(shapeById("upper")?.slots.length, 1);
  assert.equal(SHAPES.length, 12);
});

test("new column names stay header-safe", () => {
  assert.equal(validColumnName("total"), true);
  assert.equal(validColumnName("unit price"), true);
  assert.equal(validColumnName("2x"), false);
  assert.equal(validColumnName(""), false);
});
