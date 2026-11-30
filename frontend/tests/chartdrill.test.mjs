// Chart drill-down clauses: same grammar as filter chips, refuse separators.
import test from "node:test";
import assert from "node:assert/strict";
import { drillClause, drillMessage } from "../src/lib/chartdrill.ts";

test("a category becomes one equality clause", () => {
  assert.equal(drillClause("city", "CDMX"), "city=CDMX");
  assert.equal(drillClause("amount", "100"), "amount=100");
  assert.equal(drillClause("city", "a|b"), null);
  assert.equal(drillClause("", "x"), null);
  assert.equal(drillMessage("city", "CDMX"), "已按 city = CDMX 筛选（点击筛选条可清除）");
});
