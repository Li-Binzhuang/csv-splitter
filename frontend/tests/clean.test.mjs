// Cleaning defaults: output names, dedupe key defaults, split hints.
import test from "node:test";
import assert from "node:assert/strict";
import { dedupeOutputName, defaultDedupeKeys, splitNameHints } from "../src/lib/clean.ts";

test("derived names never reuse the original path", () => {
  assert.equal(dedupeOutputName("orders.csv"), "orders.deduped.csv");
  assert.equal(dedupeOutputName("/tmp/big.tsv"), "big.deduped.csv");
  assert.equal(dedupeOutputName("no-ext"), "no-ext.deduped.csv");
});

test("small sheets preselect all columns; large ones start empty", () => {
  assert.deepEqual(defaultDedupeKeys(["a", "b"]), ["a", "b"]);
  assert.deepEqual(defaultDedupeKeys(Array.from({ length: 9 }, (_, i) => `c${i}`)), []);
  assert.equal(splitNameHints("full"), "full_1, full_2");
});
