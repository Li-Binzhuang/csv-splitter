// Column kinds: normalization, counts and whole-kind toggling.
import test from "node:test";
import assert from "node:assert/strict";
import { kindCounts, kindOf, normalizeKind, toggleKind } from "../src/lib/kinds.ts";

const schema = [
  { name: "id", kind: "number" },
  { name: "city", kind: "text" },
  { name: "when", kind: "date" },
  { name: "odd", kind: "weird" },
];

test("unknown kinds fall back to text", () => {
  assert.equal(normalizeKind("NUMBER"), "number");
  assert.equal(normalizeKind(undefined), "text");
  assert.equal(normalizeKind("weird"), "text");
  assert.equal(kindOf(schema, "odd"), "text");
  assert.equal(kindOf(schema, "absent"), "text");
});

test("counts keep a stable order and drop empty kinds", () => {
  assert.deepEqual(kindCounts(schema), [
    { kind: "number", count: 1 },
    { kind: "date", count: 1 },
    { kind: "text", count: 2 },
  ]);
  assert.deepEqual(kindCounts(null), []);
});

test("toggling a kind hides all of it, then shows it again", () => {
  const all = ["id", "city", "when", "odd"];
  const hiddenText = toggleKind(schema, all, [], "text");
  assert.deepEqual(hiddenText, ["city", "odd"]);
  assert.deepEqual(toggleKind(schema, all, hiddenText, "text"), []);
});

test("toggling never hides every column", () => {
  const all = ["city"];
  assert.deepEqual(toggleKind([{ name: "city", kind: "text" }], all, [], "text"), []);
});
