// Cell rules: parse, single-value warnings, unique/range violation counts.
import test from "node:test";
import assert from "node:assert/strict";
import { CELL_RULES_V1, countViolations, parseCellRule, ruleViolation, warningsFor } from "../src/lib/cellrules.ts";

test("parse and single-value checks", () => {
  assert.deepEqual(parseCellRule("amount>=100"), { column: "amount", kind: ">=", value: "100" });
  assert.deepEqual(parseCellRule("city:not-empty"), { column: "city", kind: "not-empty", value: "" });
  assert.equal(parseCellRule(""), null);
  assert.equal(ruleViolation("", { column: "city", kind: "not-empty", value: "" }), "不能为空");
  assert.equal(ruleViolation("abc", { column: "amount", kind: "numeric", value: "" }), "必须是数字");
  assert.equal(ruleViolation("2.5", { column: "qty", kind: "int", value: "" }), "必须是整数");
  assert.equal(ruleViolation("2026-02-30", { column: "ts", kind: "date", value: "" }), "必须是日期（YYYY-MM-DD）");
  assert.equal(ruleViolation("5", { column: "amount", kind: ">=", value: "10" }), "必须满足 >=10");
  assert.deepEqual(warningsFor("", ["city:not-empty", "amount>=10"], "city"), ["不能为空"]);
  assert.equal(CELL_RULES_V1, "csvx.cellrules.v1");
});

test("violations count across rows, unique counts duplicates after the first", () => {
  const rows = [
    ["", "5", "a"],
    ["x", "15", "b"],
    ["y", "-3", "a"],
    ["z", "7", "c"],
  ];
  const columns = ["city", "amount", "code"];
  const checks = ["city:not-empty", "amount>=0", "code:unique"];
  assert.equal(countViolations(rows, columns, checks), 3);
  assert.equal(countViolations(rows, columns, ["city:not-empty"]), 1);
});

// A stored entry that is not a string (old shape, hand-edited storage) is skipped. It used
// to reach .trim() and surface as `e.trim is not a function` while writing a cell.
test("a malformed stored rule is skipped, not thrown", async () => {
  const { parseCellRule, warningsFor } = await import("../src/lib/cellrules.ts");
  const junk = [{ column: "amount", rule: "unique" }];
  assert.equal(parseCellRule(junk), null);
  assert.deepEqual(warningsFor("20", junk, "amount"), []);
  // A good entry next to a bad one still works.
  assert.deepEqual(warningsFor("abc", [junk, "amount:numeric"], "amount"), ["必须是数字"]);
});
