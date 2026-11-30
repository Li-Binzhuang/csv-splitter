// Column aliases: display name, cleaning, clearing and defaults.
import test from "node:test";
import assert from "node:assert/strict";
import {
  aliasFor,
  aliasLabel,
  cleanAlias,
  displayName,
  setAlias,
} from "../src/lib/colalias.ts";

test("a header shows the alias, or the real name when none is set", () => {
  let store = setAlias({}, "big.csv", "amount", "金额");
  assert.equal(displayName(store, "big.csv", "amount"), "金额");
  assert.equal(displayName(store, "big.csv", "city"), "city");
  assert.equal(displayName(store, "orders.csv", "amount"), "amount");
  store = setAlias(store, "big.csv", "amount", "");
  assert.equal(aliasFor(store, "big.csv", "amount"), "");
});

test("aliases are trimmed, collapsed and capped", () => {
  assert.equal(cleanAlias("  业务   金额  "), "业务 金额");
  assert.equal(cleanAlias("x".repeat(40)).length, 32);
  assert.equal(cleanAlias("   "), "");
});

test("setting the real name back is the same as clearing it", () => {
  let store = setAlias({}, "big.csv", "amount", "金额");
  store = setAlias(store, "big.csv", "amount", "amount");
  assert.equal(aliasFor(store, "big.csv", "amount"), "");
  assert.equal(aliasLabel(store, "big.csv", "amount"), "原名");
});
