// Chart tooltips: text and one per point.
import test from "node:test";
import assert from "node:assert/strict";
import { drillHint, tooltipCount, tooltipText } from "../src/lib/charttooltip.ts";

test("one tooltip per chart point", () => {
  assert.equal(tooltipText("Puebla", 2639), "Puebla · 2,639");
  assert.equal(tooltipText("", 0), "（空） · 0");
  assert.equal(tooltipText("x", null), "x · 0");
  assert.equal(tooltipCount([1, 2, 3, 4, 5]), 5);
  assert.equal(drillHint(true), "点击将下钻筛选");
  assert.equal(drillHint(false), "点击将高亮");
});
