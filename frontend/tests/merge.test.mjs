// Merge defaults: output names, selection and hints.
import test from "node:test";
import assert from "node:assert/strict";
import {
  defaultMergeSelection,
  mergeHint,
  mergedOutputName,
  partitionArchiveName,
} from "../src/lib/merge.ts";

test("derived names and selection", () => {
  assert.equal(mergedOutputName(["a.csv"]), "a-merged.csv");
  assert.equal(partitionArchiveName("data/m.csv"), "m-parts.tar");
  assert.deepEqual(defaultMergeSelection(["a.csv", "b.tsv", "c.xlsx", "d.csv"]), [
    "a.csv",
    "b.tsv",
    "d.csv",
  ]);
  assert.equal(mergeHint(1), "至少选择两份表");
  assert.equal(mergeHint(3), "将按表头合并 3 份表");
});
