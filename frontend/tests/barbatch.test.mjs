// Per-column data bars: toggle, default and label.
import test from "node:test";
import assert from "node:assert/strict";
import {
  barsHiddenFor,
  columnBarLabel,
  isColumnBarHidden,
  toggleColumnBar,
} from "../src/lib/barbatch.ts";

test("toggling hides then shows one column, leaving others alone", () => {
  let store = toggleColumnBar({}, "big.csv", "amount");
  assert.equal(isColumnBarHidden(store, "big.csv", "amount"), true);
  assert.equal(isColumnBarHidden(store, "big.csv", "qty"), false);
  store = toggleColumnBar(store, "big.csv", "qty");
  assert.deepEqual(barsHiddenFor(store, "big.csv"), ["amount", "qty"]);
  store = toggleColumnBar(store, "big.csv", "amount");
  assert.deepEqual(barsHiddenFor(store, "big.csv"), ["qty"]);
});

test("the label says what the click will do", () => {
  assert.equal(columnBarLabel(false), "隐藏本列数据条");
  assert.equal(columnBarLabel(true), "显示本列数据条");
});
