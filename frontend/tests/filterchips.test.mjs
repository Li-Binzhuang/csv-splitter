// Filter chips: human labels, exact removal, and unknown clauses kept verbatim.
import test from "node:test";
import assert from "node:assert/strict";
import { describeClause, isDescribed, parseClause, removeClause } from "../src/lib/filterchips.ts";

test("value and presence clauses become short sentences", () => {
  assert.equal(describeClause("city=Puebla"), "city 等于 Puebla");
  assert.equal(describeClause("name~par"), "name 包含 par");
  assert.equal(describeClause("amount>=100"), "amount 不小于 100");
  assert.equal(describeClause("note empty"), "note 为空");
  assert.equal(describeClause("note notempty"), "note 非空");
});

test("a clause with no operator is shown verbatim instead of guessed", () => {
  assert.equal(isDescribed("city"), false);
  assert.equal(describeClause("city"), "city");
  assert.deepEqual(parseClause("city=Puebla"), { column: "city", op: "=", value: "Puebla" });
});

test("removing a chip removes only that clause", () => {
  const clauses = ["city=Puebla", "amount>=100", "note empty"];
  assert.deepEqual(removeClause(clauses, 1), ["city=Puebla", "note empty"]);
  assert.deepEqual(removeClause(clauses, 9), clauses);
});
