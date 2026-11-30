// Conditional formatting: comparisons, text match, first-rule-wins colour.
import test from "node:test";
import assert from "node:assert/strict";
import {
  addRule,
  colorFor,
  matches,
  removeRule,
} from "../src/lib/conditional.ts";

const rule = (op, value) => ({ id: `${op}${value}`, column: "amount", op, value, color: "#ffd6d6" });

test("numeric comparisons use numbers, not strings", () => {
  assert.equal(matches(rule(">", "100"), "99"), false);
  assert.equal(matches(rule(">", "100"), "101"), true);
  assert.equal(matches(rule(">=", "100"), "100"), true);
  assert.equal(matches(rule("<", "0.5"), "0.25"), true);
  assert.equal(matches(rule("=", "1,000"), "1000"), true);
});

test("text rules compare text and contains is substring", () => {
  assert.equal(matches(rule("=", "paris"), "paris"), true);
  assert.equal(matches(rule("=", "paris"), "Paris"), false, "case-sensitive on purpose");
  assert.equal(matches(rule("~", "ari"), "paris"), true);
  assert.equal(matches(rule("empty", ""), ""), true);
  assert.equal(matches(rule("notempty", ""), "x"), true);
});

test("the first matching rule decides the colour", () => {
  const rules = [
    { id: "a", column: "city", op: "=", value: "paris", color: "#red" },
    { id: "b", column: "city", op: "notempty", value: "", color: "#blue" },
  ];
  assert.equal(colorFor(rules, "city", "paris"), "#red");
  assert.equal(colorFor(rules, "city", "berlin"), "#blue");
  assert.equal(colorFor(rules, "city", ""), null);
  assert.equal(colorFor(rules, "amount", "10"), null, "other columns never match");
});

test("add and remove keep the rule list", () => {
  const rules = addRule([], { id: "x", column: "a", op: "=", value: "1", color: "#c" });
  assert.equal(rules.length, 1);
  assert.equal(removeRule(rules, "x").length, 0);
});
