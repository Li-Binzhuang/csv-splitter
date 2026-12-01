// Clause preview text for the hover tooltip.
import test from "node:test";
import assert from "node:assert/strict";
import { clausePreview, clausePreviewCount } from "../src/lib/favclausehint.ts";

test("clause preview summarizes clauses", () => {
  const fav = {
    name: "Big",
    path: "orders.csv",
    clauses: ["city=CDMX", "amount>=1000", "paid=true", "note=x"],
    mode: "all",
  };
  assert.equal(clausePreview(fav), "city=CDMX · amount>=1000 · paid=true · +1");
  assert.equal(clausePreview(fav, 2), "city=CDMX · amount>=1000 · +2");
  assert.equal(clausePreview({ ...fav, clauses: ["a=1"] }), "a=1");
  assert.equal(clausePreviewCount([fav]), 1);
});
