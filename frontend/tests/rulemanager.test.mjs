// Conditional-format rule manager: one row per stored rule, readable words,
// deletion touches exactly one rule, and the store round-trips safely.
import test from "node:test";
import assert from "node:assert/strict";
import {
  RULES_KEY,
  dropRule,
  parseRuleStore,
  ruleRows,
  rulesFor,
  rulesSummary,
  withRules,
} from "../src/lib/rulemanager.ts";
import { RULE_COLORS } from "../src/lib/conditional.ts";

const rule = (id, column, op, value, color = RULE_COLORS[0].value) => ({
  id,
  column,
  op,
  value,
  color,
});

const sample = [
  rule("r1", "amount", ">=", "1000", RULE_COLORS[0].value),
  rule("r2", "city", "~", "Pue", RULE_COLORS[1].value),
  rule("r3", "note", "empty", ""),
];

// Acceptance for area CM: the manager's row count equals the stored rule count.
test("the manager shows one row per stored rule", () => {
  assert.equal(ruleRows(sample).length, sample.length);
  assert.equal(ruleRows([]).length, 0);
  for (let count = 1; count <= 6; count += 1) {
    const rules = sample.slice(0, Math.min(count, 3));
    assert.equal(ruleRows(rules).length, rules.length);
  }
});

test("rows read as words: column, condition, value and colour name", () => {
  const [first, second, third] = ruleRows(sample);
  assert.equal(first.column, "amount");
  assert.equal(first.condition, "≥");
  assert.equal(first.value, "1000");
  assert.equal(first.colorName, "红");
  assert.equal(first.summary, "amount ≥ 1000 · 红");
  assert.equal(second.condition, "包含");
  assert.equal(third.value, "", "value-free operators keep no value");
  assert.match(third.summary, /为空/);
});

test("deleting a row removes exactly that rule and keeps the order", () => {
  const next = dropRule(sample, "r2");
  assert.deepEqual(
    next.map((entry) => entry.id),
    ["r1", "r3"],
  );
  assert.deepEqual(dropRule(sample, "missing"), sample);
  assert.equal(dropRule(sample, "r1").length, sample.length - 1);
});

test("the summary counts rules and covered columns", () => {
  assert.equal(rulesSummary([]), "还没有条件格式规则");
  assert.equal(rulesSummary(sample), "3 条规则 · 覆盖 3 列");
  assert.equal(rulesSummary([sample[0], rule("r4", "amount", "<", "5")]), "2 条规则 · 覆盖 1 列");
});

test("the store keeps each sheet separate and drops empty sheets", () => {
  let store = withRules({}, "orders.csv", sample);
  store = withRules(store, "big.csv", [sample[0]]);
  assert.equal(rulesFor(store, "orders.csv").length, 3);
  assert.equal(rulesFor(store, "big.csv").length, 1);
  store = withRules(store, "big.csv", []);
  assert.deepEqual(rulesFor(store, "big.csv"), []);
  assert.equal(Object.keys(store).includes("big.csv"), false, "an empty list leaves no key");
});

test("parsing rejects garbage rules but keeps the valid ones", () => {
  assert.deepEqual(parseRuleStore(null), {});
  assert.deepEqual(parseRuleStore("not json"), {});
  assert.deepEqual(parseRuleStore("[]"), {});
  const stored = JSON.stringify({
    "orders.csv": [
      { id: "a", column: "amount", op: ">", value: "10", color: "#ffd6d6" },
      { id: "b", column: "", op: ">", value: "10", color: "#ffd6d6" },
      { id: "c", column: "city", op: "nope", value: "x", color: "#ffd6d6" },
      { column: "no-id", op: "=", value: "x", color: "#ffd6d6" },
    ],
    "bad.csv": "nope",
  });
  const parsed = parseRuleStore(stored);
  assert.deepEqual(Object.keys(parsed), ["orders.csv"]);
  assert.equal(parsed["orders.csv"].length, 1);
  assert.equal(parsed["orders.csv"][0].id, "a");
  assert.equal(RULES_KEY, "csvx.rules.v1");
});

test("a stored rule list survives write → read unchanged", () => {
  const raw = JSON.stringify(withRules({}, "orders.csv", sample));
  const back = rulesFor(parseRuleStore(raw), "orders.csv");
  assert.deepEqual(back, sample);
});
