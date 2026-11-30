// Type override: effective kind, set/clear, labels.
import test from "node:test";
import assert from "node:assert/strict";
import {
  effectiveKind,
  overrideFor,
  overrideLabel,
  restoreTypeLabel,
  setTypeOverride,
} from "../src/lib/typecoverride.ts";

test("an override replaces the inferred kind and can be cleared", () => {
  let store = setTypeOverride({}, "big.csv", "cust_no", "number");
  assert.equal(overrideFor(store, "big.csv", "cust_no"), "number");
  assert.equal(effectiveKind("text", overrideFor(store, "big.csv", "cust_no")), "number");
  store = setTypeOverride(store, "big.csv", "cust_no", null);
  assert.equal(overrideFor(store, "big.csv", "cust_no"), null);
  assert.equal(effectiveKind("text", null), "text");
});

test("the label says whether the type was inferred or marked", () => {
  assert.equal(overrideLabel("text", null), "推断类型：文本");
  assert.equal(overrideLabel(undefined, "number"), "当前标记：数字");
  assert.equal(overrideLabel("number", "text"), "当前标记：文本");
});

test("the restore action only appears useful when a type was forced", () => {
  assert.equal(restoreTypeLabel(null), "当前已是推断类型");
  assert.equal(restoreTypeLabel("text"), "恢复推断类型");
});
