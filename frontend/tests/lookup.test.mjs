// Lookup defaults: derived output, readiness, hints.
import test from "node:test";
import assert from "node:assert/strict";
import { lookupHint, lookupOutputName, lookupReady } from "../src/lib/lookup.ts";

test("lookup needs both keys and at least one column", () => {
  assert.equal(lookupOutputName("data/orders.csv"), "orders-lookup.csv");
  assert.equal(lookupReady("city", "ref.csv", "city", ["region"]), true);
  assert.equal(lookupReady("city", "ref.csv", "city", []), false);
  assert.equal(lookupReady("", "ref.csv", "city", ["region"]), false);
  assert.equal(lookupHint([]), "至少选择一列带过来");
  assert.equal(lookupHint(["region", "manager"]), "从源表带过来 2 列（匹配不到显示 #N/A）");
});
