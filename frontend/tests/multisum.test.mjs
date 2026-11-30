// Multi-summary helpers: names, default selection, readiness and totals.
import test from "node:test";
import assert from "node:assert/strict";
import { defaultSummaryFiles, summaryFileName, summaryMessage, summaryReady, totalOf } from "../src/lib/multisum.ts";

test("names, selection and readiness", () => {
  assert.equal(summaryFileName(["a.csv", "b.csv"]), "multi-summary.csv");
  assert.equal(summaryFileName([]), "summary.csv");
  assert.deepEqual(defaultSummaryFiles(["a.csv", "b.xlsx", "c.csv"]), ["a.csv", "c.csv"]);
  assert.equal(summaryReady(["a.csv", "b.csv"], ["city"], "amount"), true);
  assert.equal(summaryReady(["a.csv"], ["city"], "amount"), false);
  assert.equal(summaryReady(["a.csv", "b.csv"], [], "amount"), false);
});

test("totals and message", () => {
  assert.equal(totalOf([["x", "3"], ["y", "7"]]), 10);
  assert.equal(totalOf([["x", "not-number"]]), 0);
  assert.equal(summaryMessage(30, 4), "合并 30 行 → 汇总 4 组");
});
