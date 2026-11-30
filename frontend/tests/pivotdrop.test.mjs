// Pivot drops: rows append, column replaces, values carry the chosen aggregate.
import test from "node:test";
import assert from "node:assert/strict";
import { dropField, dropLabel } from "../src/lib/pivotdrop.ts";

test("each zone keeps its own invariants", () => {
  const base = { rows: [], cols: "", values: [] };
  assert.deepEqual(dropField(base, "rows", "city", "sum").rows, ["city"]);
  assert.equal(dropField(base, "columns", "month", "sum").cols, "month");
  assert.deepEqual(dropField(base, "values", "amount", "mean").values, [
    { column: "amount", op: "mean" },
  ]);
  assert.equal(dropField(base, "rows", "", "sum"), base);
  assert.equal(dropLabel("values", "amount"), "汇总 amount");
});
