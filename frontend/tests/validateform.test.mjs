// Visual validation rules and the gate brief, all without typed expressions.
import test from "node:test";
import assert from "node:assert/strict";
import {
  RULES,
  addCheck,
  buildCheck,
  checksText,
  gateBrief,
  removeCheck,
} from "../src/lib/validateform.ts";

test("value-free rules and comparison rules both build", () => {
  assert.equal(buildCheck("city", "not-empty"), "city:not-empty");
  assert.equal(buildCheck("qty", ">=", "0"), "qty>=0");
  assert.equal(buildCheck("qty", ">=", ""), null, "comparisons need a value");
  assert.equal(buildCheck("", "int"), null);
  assert.equal(buildCheck("qty", "nope"), null);
});

test("chips dedupe and serialize with semicolons", () => {
  let checks = addCheck([], "city:not-empty");
  checks = addCheck(checks, "qty>=0");
  checks = addCheck(checks, "city:not-empty");
  assert.deepEqual(checks, ["city:not-empty", "qty>=0"]);
  assert.equal(checksText(checks), "city:not-empty;qty>=0");
  assert.deepEqual(removeCheck(checks, "qty>=0"), ["city:not-empty"]);
});

test("every rule has a label and the gate brief names its fields", () => {
  for (const rule of RULES) assert.ok(rule.label.length > 0);
  assert.equal(gateBrief("100", "0", ["id", "cust_no"]), "minRows=100 · maxEmpty=0 · unique=id,cust_no");
  assert.equal(gateBrief("", "", []), "minRows=— · maxEmpty=— · unique=—");
});
