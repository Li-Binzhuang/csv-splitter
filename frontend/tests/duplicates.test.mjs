// Duplicate detection: count filter, clauses and hint.
import test from "node:test";
import assert from "node:assert/strict";
import { duplicateClauses, duplicateHint, duplicateValues, DUPLICATE_LIMIT } from "../src/lib/duplicates.ts";

test("only values seen more than once survive, in backend order", () => {
  const rows = [["a", "5"], ["b", "1"], ["", "9"], ["c|d", "4"], ["e", "2"]];
  assert.deepEqual(duplicateValues(rows), [{ value: "a", count: 5 }, { value: "e", count: 2 }]);
  assert.deepEqual(duplicateValues(rows, 1), [{ value: "a", count: 5 }]);
  assert.equal(DUPLICATE_LIMIT, 8);
});

test("clauses and hint describe the selection", () => {
  assert.deepEqual(duplicateClauses("city", ["Puebla", "CDMX"]), ["city=Puebla", "city=CDMX"]);
  assert.equal(duplicateHint(0), "本列没有重复值");
  assert.equal(duplicateHint(2), "已筛出 2 个重复取值（其余取值隐藏）");
});
