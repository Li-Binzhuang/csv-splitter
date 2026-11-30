// Formula history: accept only '=', dedupe, cap and labels.
import test from "node:test";
import assert from "node:assert/strict";
import { cleanFormula, historyLabel, pushFormula } from "../src/lib/formulahistory.ts";

test("only '=' formulas are remembered, newest first", () => {
  let history = pushFormula([], "=SUM(amount)");
  history = pushFormula(history, "=AVERAGE(amount)");
  assert.deepEqual(history, ["=AVERAGE(amount)", "=SUM(amount)"]);
  assert.deepEqual(pushFormula(history, "amount*2"), history);
  assert.deepEqual(pushFormula(history, ""), history);
});

test("a repeated formula moves to the top without duplicating", () => {
  const history = pushFormula(["=AVERAGE(amount)", "=SUM(amount)"], "=SUM(amount)");
  assert.deepEqual(history, ["=SUM(amount)", "=AVERAGE(amount)"]);
});

test("whitespace is normalised, the list is capped and labels shorten", () => {
  assert.equal(cleanFormula("  =SUM(  amount ) "), "=SUM( amount )");
  const many = ["=1", "=2", "=3", "=4", "=5", "=6"].reduce((list, item) => pushFormula(list, item), []);
  assert.equal(many.length, 5);
  assert.match(historyLabel("=" + "x".repeat(60)), /…$/);
});
