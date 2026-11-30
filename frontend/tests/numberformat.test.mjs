// Number formats: display-only grouping, fixed decimals and percent.
import test from "node:test";
import assert from "node:assert/strict";
import {
  formatValue,
  parseNumber,
  setRule,
  styleOption,
} from "../src/lib/numberformat.ts";

const rule = (style, decimals = 0) => ({ column: "amount", style, decimals });

test("plain leaves the backend text exactly as it is", () => {
  assert.equal(formatValue("145.93", undefined), "145.93");
  assert.equal(formatValue("145.93", rule("plain")), "145.93");
  assert.equal(formatValue("not a number", rule("fixed", 2)), "not a number");
});

test("thousands groups whole thousand blocks", () => {
  assert.equal(formatValue("1234567", rule("thousands")), "1,234,567");
  assert.equal(formatValue("-2500000.5", rule("thousands")), "-2,500,001");
  assert.equal(formatValue("999", rule("thousands")), "999");
});

test("fixed keeps the requested decimals and percent scales by 100", () => {
  assert.equal(formatValue("145.93", rule("fixed", 2)), "145.93");
  assert.equal(formatValue("145.9", rule("fixed", 1)), "145.9");
  assert.equal(formatValue("145.93", rule("percent", 2)), "14593.00%");
  assert.equal(formatValue("0.25", rule("percent", 0)), "25%");
});

test("parsing tolerates grouped text but rejects blanks", () => {
  assert.equal(parseNumber("1,234.5"), 1234.5);
  assert.equal(parseNumber(""), null);
  assert.equal(styleOption("percent")?.needsDecimals, true);
});

test("one rule per column and plain removes it", () => {
  let rules = setRule([], rule("fixed", 2));
  rules = setRule(rules, { column: "amount", style: "percent", decimals: 1 });
  assert.equal(rules.length, 1);
  assert.equal(rules[0].style, "percent");
  assert.equal(setRule(rules, { column: "amount", style: "plain", decimals: 0 }).length, 0);
});
