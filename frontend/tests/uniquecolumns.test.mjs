// Unique-value column list: selection, text and label.
import test from "node:test";
import assert from "node:assert/strict";
import {
  constantColumns,
  constantColumnsCopyLabel,
  constantColumnsCopyText,
  uniqueColumns,
  uniqueColumnsCopyLabel,
  uniqueColumnsCopyText,
} from "../src/lib/uniquecolumns.ts";

const rows = [
  { name: "id", kind: "number", empty: 0, distinct: 5000, sampled: 5000, top: [] },
  { name: "city", kind: "text", empty: 0, distinct: 8, sampled: 5000, top: [] },
  { name: "all_same", kind: "text", empty: 0, distinct: 1, sampled: 5000, top: [] },
];

test("only columns with more than one distinct value are listed", () => {
  assert.deepEqual(uniqueColumns(rows), [
    { name: "id", distinct: 5000 },
    { name: "city", distinct: 8 },
  ]);
  assert.equal(uniqueColumnsCopyText(rows), "id\t5000\ncity\t8");
  assert.equal(uniqueColumnsCopyLabel(rows), "复制唯一值列清单（2）");
});

test("constant columns list and copy only single-value columns", () => {
  assert.deepEqual(constantColumns(rows), ["all_same"]);
  assert.equal(constantColumnsCopyText(rows), "all_same");
  assert.equal(constantColumnsCopyLabel(rows), "复制常量列清单（1）");
});
