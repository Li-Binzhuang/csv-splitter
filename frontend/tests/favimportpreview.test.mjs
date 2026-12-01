// Import preview lists one name per file entry.
import test from "node:test";
import assert from "node:assert/strict";
import { importConflictNames, importConflictSummary, importPreviewCount, importPreviewNames, importPreviewSummary } from "../src/lib/favimportpreview.ts";

test("import preview count equals file entries", () => {
  const favs = [
    { name: "A", path: "orders.csv", clauses: ["city=CDMX"], mode: "all" },
    { name: "B", path: "orders.csv", clauses: ["amount>=1000"], mode: "any" },
  ];
  assert.deepEqual(importPreviewNames(favs), ["A", "B"]);
  assert.equal(importPreviewCount(favs), 2);
  assert.equal(importPreviewSummary(favs), "将导入 2 条收藏");
  assert.equal(importPreviewSummary([]), "文件中没有可用收藏");
});

test("import preview marks duplicate names", () => {
  const incoming = [
    { name: "A", path: "orders.csv", clauses: ["city=CDMX"], mode: "all" },
    { name: "B", path: "orders.csv", clauses: ["amount>=1000"], mode: "any" },
  ];
  assert.deepEqual(importConflictNames(incoming, ["A"]), ["A"]);
  assert.equal(importConflictSummary(["A"]), "1 条重名将跳过");
  assert.equal(importConflictSummary([]), "无重名冲突");
});
