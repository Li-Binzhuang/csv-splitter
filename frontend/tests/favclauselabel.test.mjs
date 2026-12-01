// Clause count labels per saved set.
import test from "node:test";
import assert from "node:assert/strict";
import { clauseCountLabel, clauseCountLabels } from "../src/lib/favclauselabel.ts";

test("clause count label matches clauses", () => {
  const favs = [
    { name: "A", path: "orders.csv", clauses: ["a=1"], mode: "all" },
    { name: "B", path: "orders.csv", clauses: ["a=1", "b=2", "c=3"], mode: "any" },
  ];
  assert.equal(clauseCountLabel(favs[0]), "1 条条件");
  assert.equal(clauseCountLabel(favs[1]), "3 条条件");
  assert.deepEqual(clauseCountLabels(favs), ["1 条条件", "3 条条件"]);
});
