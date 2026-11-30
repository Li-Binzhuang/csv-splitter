// Rule templates: parse/save, per-sheet filtering, remap onto one column.
import test from "node:test";
import assert from "node:assert/strict";
import {
  applyRuleTemplate,
  parseRuleTemplates,
  removeRuleTemplate,
  RULE_TEMPLATES_V1,
  ruleTemplateSummary,
  ruleTemplatesFor,
  saveRuleTemplate,
} from "../src/lib/ruletemplate.ts";

const rules = [
  { id: "a", column: "amount", op: ">", value: "100", color: "#ffd6d6" },
  { id: "b", column: "amount", op: "empty", value: "", color: "#fff3bf" },
];
const tpl = { name: "高亮", path: "orders.csv", rules };

test("templates round-trip and stay per sheet", () => {
  const map = saveRuleTemplate(parseRuleTemplates(null), tpl);
  const back = parseRuleTemplates(JSON.stringify(map));
  assert.deepEqual(ruleTemplatesFor(back, "orders.csv").map((t) => t.name), ["高亮"]);
  assert.equal(ruleTemplatesFor(back, "big.csv").length, 0);
  assert.equal(removeRuleTemplate(back, "高亮")["高亮"], undefined);
  assert.equal(parseRuleTemplates("junk")["x"], undefined);
  assert.equal(RULE_TEMPLATES_V1, "csvx.ruletemplates.v1");
});

test("applying remaps all rules onto the target column", () => {
  const current = [{ id: "x", column: "amount", op: "<", value: "5", color: "#000" }];
  const next = applyRuleTemplate(current, tpl, "qty");
  assert.equal(next.length, 3);
  assert.deepEqual(next.filter((r) => r.column === "qty").map((r) => r.color), ["#ffd6d6", "#fff3bf"]);
  assert.equal(next.filter((r) => r.column === "amount").length, 1);
  assert.equal(ruleTemplateSummary(tpl), "2 条规则");
});
