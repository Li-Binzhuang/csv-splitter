// Quality: score arithmetic, check text and validate-count aggregation.
import test from "node:test";
import assert from "node:assert/strict";
import { qualityBrief, qualityChecks, qualityScore, validateCounts } from "../src/lib/quality.ts";

test("score drops for empty/mixed/duplicate and grades", () => {
  assert.deepEqual(qualityScore({ rows: 100, emptyCells: 0, mixedColumns: 0, duplicateValues: 0 }).score, 100);
  assert.equal(qualityScore({ rows: 100, emptyCells: 20, mixedColumns: 1, duplicateValues: 5 }).score < 80, true);
  assert.equal(qualityScore({ rows: 0, emptyCells: 0, mixedColumns: 0, duplicateValues: 0 }).grade, "无数据");
  assert.equal(qualityChecks(["id", "city"]), "id:unique;id:not-empty;city:unique;city:not-empty");
  assert.deepEqual(
    validateCounts([
      { rule: "id:unique", count: 2 },
      { rule: "city:not-empty", count: 3 },
    ]),
    { unique: 2, empty: 3 },
  );
  assert.equal(qualityBrief({ rows: 10, emptyCells: 2, mixedColumns: 1, duplicateValues: 2 }), "2 空值 · 1 混类型列 · 2 重复值");
});
