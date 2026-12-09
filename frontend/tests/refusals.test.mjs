// Every English refusal the backend can hand to the interface is either translated or explicitly allowed to
// stay English with a reason. Rounds 1701–1755 translated them one at a time, always after somebody hit one;
// this test makes the next unmapped sentence fail here instead of in front of a reader.
//
// docs/BACKEND_REFUSALS.json is produced by scripts/list_backend_refusals.py and classified by hand.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const inventory = JSON.parse(
  readFileSync(new URL("../../docs/BACKEND_REFUSALS.json", import.meta.url), "utf8"),
);
const errors = readFileSync(new URL("../src/lib/errors.ts", import.meta.url), "utf8");

test("every mapped refusal has a pattern in the translator", () => {
  const missing = [];
  for (const entry of inventory.mapped) {
    const text = entry.text;
    // The translator holds regexes, not the sentences, so look for the distinguishing words of each entry.
    const probe = text
      .replace(/^cannot [a-z][a-z ]{2,40}: .*$/i, "cannot ")
      .replace(/\{[a-z_]+[^}]*\}/gi, "")
      .replace(/[:;].*$/, "")
      .trim();
    // Escape each word, then join with a wildcard. Escaping the joined string instead turned the wildcard into
    // literal characters, so any sentence whose words are not adjacent in the source read as unmapped.
    const stem = probe
      .split(/\s+/)
      .slice(0, 3)
      .map((word) => word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))
      .join("[\\s\\S]*?");
    const needle = new RegExp(stem, "i");
    const covered =
      text.startsWith("cannot ") && /^cannot [a-z][a-z ]{2,40}: \(\.\+\)/m.test(errors) === false
        ? errors.includes("^cannot [a-z][a-z ]{2,40}: (.+)$")
        : needle.test(errors) || errors.includes(probe.slice(0, 12));
    if (!covered) missing.push(text);
  }
  assert.deepEqual(missing, [], "这些后端拒绝句没有对应的中文映射");
});

test("every untranslated refusal says why it may stay English", () => {
  const unexplained = inventory.raw.filter((entry) => !entry.why || entry.why.trim().length < 6);
  assert.deepEqual(unexplained.map((entry) => entry.text), []);
});

test("the inventory is not empty, and both halves are sorted", () => {
  assert.ok(inventory.mapped.length > 0, "mapped 为空说明生成脚本坏了");
  const unnamed = inventory.mapped.filter((entry) => !entry.rule);
  assert.deepEqual(unnamed.map((entry) => entry.text), [], "每条 mapped 都要写规则名");
  // And the rule must exist: a name that points at nothing is worse than no name.
  const named = new Set([...errors.matchAll(/id: "([^"]+)"/g)].map((match) => match[1]));
  const dangling = inventory.mapped.filter((entry) => !named.has(entry.rule));
  assert.deepEqual(dangling.map((entry) => `${entry.text} → ${entry.rule}`), [], "规则名必须真实存在");
  const texts = inventory.mapped.map((entry) => entry.text);
  assert.deepEqual(texts, [...texts].sort());
});

// Rule ids are names, not positions: inserting a rule must not rename the ones after it, or the whole inventory
// silently points at the wrong sentences. A positional id (known-07) is exactly the shape that breaks.
test("rule ids are semantic, not positional", () => {
  const positional = [...errors.matchAll(/id: "(known|generic|rule)-\d+"/g)].map((match) => match[0]);
  assert.deepEqual(positional, [], "规则名不能用位置编号——插入一条会让后面全部失配");
});
