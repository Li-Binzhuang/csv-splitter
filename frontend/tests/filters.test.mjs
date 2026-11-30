// Column-filter grammar: pinned so the toolbar cannot silently emit a clause the
// backend would reject (see crates/core/src/filter.rs and serve.rs filter_clause).
import test from "node:test";
import assert from "node:assert/strict";
import { buildClause, joinClauses, operatorsFor } from "../src/lib/filters.ts";

test("operators follow the schema kind", () => {
  const text = operatorsFor("text").map((op) => op.token);
  assert.deepEqual(text, ["=", "!=", "~", "empty", "notempty"]);
  const number = operatorsFor("number").map((op) => op.token);
  assert.deepEqual(number, ["=", "!=", ">", ">=", "<", "<="]);
  assert.deepEqual(operatorsFor("date").map((op) => op.token), number);
  assert.deepEqual(
    operatorsFor("empty").map((op) => op.token),
    ["empty", "notempty"],
  );
  assert.deepEqual(operatorsFor(undefined).map((op) => op.token), text);
});

test("clauses use the backend's operator tokens", () => {
  assert.equal(buildClause("city", "=", "berlin"), "city=berlin");
  assert.equal(buildClause("name", "~", "alp"), "name~alp");
  assert.equal(buildClause("amount", ">=", "30"), "amount>=30");
  assert.equal(buildClause("city", "empty", ""), "city empty");
  assert.equal(buildClause("city", "notempty", " "), "city notempty");
});

test("invalid inputs never become a clause", () => {
  assert.equal(buildClause("", "=", "x"), null);
  assert.equal(buildClause("city", "=", "  "), null, "blank value is not a filter");
  assert.equal(buildClause("city", "~", ""), null);
});

test("clauses join with the AND separator the backend accepts", () => {
  assert.equal(joinClauses([]), "");
  assert.equal(joinClauses(["city=berlin"]), "city=berlin");
  assert.equal(joinClauses(["city=berlin", "amount>30"]), "city=berlin|amount>30");
  assert.equal(joinClauses(["", " city=berlin "]), " city=berlin ");
});
