// Validation panel helpers: check splitting and a compact summary.
import test from "node:test";
import assert from "node:assert/strict";
import { MAX_CHECKS, parseChecks, summarize } from "../src/lib/checks.ts";

test("checks split on semicolons and lose blanks", () => {
  assert.deepEqual(parseChecks("qty>=0; city:not-empty"), ["qty>=0", "city:not-empty"]);
  assert.deepEqual(parseChecks("  ; a:date ;; "), ["a:date"]);
  assert.deepEqual(parseChecks(""), []);
});

test("the list is capped", () => {
  const many = Array.from({ length: MAX_CHECKS + 3 }, (_, i) => `c${i}>=0`).join(";");
  assert.equal(parseChecks(many).length, MAX_CHECKS);
});

test("summary counts rows and failures", () => {
  const report = {
    rows: 6003,
    checked: 6003,
    partial: false,
    truncated: false,
    ok: true,
    violations: [],
    counts: [],
    columns: [],
  };
  assert.equal(summarize(report), "已检查 6,003 行 · 通过");
  assert.equal(
    summarize({ ...report, ok: false, violations: [{ row: 2, column: "city", rule: "not-empty", value: "" }] }),
    "已检查 6,003 行 · 1 处不合规",
  );
});
