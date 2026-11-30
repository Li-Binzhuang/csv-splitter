// Column shortcuts: the three clauses come from the same builder as the dialog.
import test from "node:test";
import assert from "node:assert/strict";
import {
  emptyClause,
  notEmptyClause,
  quickValues,
  valueClause,
} from "../src/lib/columnmenu.ts";

test("empty and not-empty are value-free clauses", () => {
  assert.equal(emptyClause("city"), "city empty");
  assert.equal(notEmptyClause("city"), "city notempty");
  assert.equal(emptyClause(""), null);
});

test("a picked value becomes an equals clause without syntax typing", () => {
  assert.equal(valueClause("city", "Puebla"), "city=Puebla");
  assert.equal(valueClause("city", ""), null);
});

test("quick values drop empties and cap the list", () => {
  const top = [["", 9], ["Puebla", 8], ["Merida", 7]];
  assert.deepEqual(quickValues(top), [
    { value: "Puebla", count: 8 },
    { value: "Merida", count: 7 },
  ]);
  assert.equal(quickValues(top, 1).length, 1);
});
