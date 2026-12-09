// Every refusal the inventory calls "mapped" is fed through describeError as a real string. A mapping that
// exists only in the file — or that no longer matches because the backend reworded the sentence — fails here
// instead of in front of a reader.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const inventory = JSON.parse(
  readFileSync(new URL("../../docs/BACKEND_REFUSALS.json", import.meta.url), "utf8"),
);

// Rust format placeholders, filled with values that keep the sentence readable.
const FILL = [
  [/\{text:\?\}/g, '"amount > 0"'],
  [/\{e\}/g, "disk is full"],
  [/\{[a-z_]+:\?\}/g, "x"],
  [/\{[a-z_]+\}/g, "prices"],
  [/\{\}/g, "city"],
];

function sample(template) {
  return FILL.reduce((text, [pattern, value]) => text.replace(pattern, value), template);
}

const hasChinese = (text) => /[\u4e00-\u9fa5]/.test(text);

test("every mapped refusal comes back in Chinese", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  const leaked = [];
  for (const entry of inventory.mapped) {
    const template = entry.text;
    const text = sample(template);
    const shown = describeError(new Error(text));
    if (!hasChinese(shown.message) || shown.message === text) leaked.push(`${text} → ${shown.message}`);
  }
  assert.deepEqual(leaked, [], "这些后端句子仍然原样显示");
});

test("the same sentences translate when they arrive as an API failure", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  const leaked = [];
  for (const entry of inventory.mapped) {
    const template = entry.text;
    const text = sample(template);
    const shown = describeError({ status: 400, message: text });
    if (!hasChinese(shown.message)) leaked.push(`${text} → ${shown.message}`);
  }
  assert.deepEqual(leaked, []);
});
