// ARIA sort: per-column state and key count.
import test from "node:test";
import assert from "node:assert/strict";
import { ariaSortCount, ariaSortFor, sortKeys } from "../src/lib/sorta11y.ts";

test("sorted headers expose one aria-sort per key", () => {
  const order = "amount:desc, city:asc";
  assert.deepEqual(sortKeys(order), [
    { column: "amount", direction: "desc" },
    { column: "city", direction: "asc" },
  ]);
  assert.equal(ariaSortFor("amount", order), "descending");
  assert.equal(ariaSortFor("city", order), "ascending");
  assert.equal(ariaSortFor("id", order), "none");
  assert.equal(ariaSortCount(order), 2);
});
