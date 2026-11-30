// Sparkline: numeric column selection, point scaling and label.
import test from "node:test";
import assert from "node:assert/strict";
import { numericSeries, sparklineLabel, sparklinePoints } from "../src/lib/sparkline.ts";

test("series picks visible numeric columns only", () => {
  const columns = ["id", "city", "amount", "qty"];
  const kinds = new Map([["id", "number"], ["city", "text"], ["amount", "number"], ["qty", "int"]]);
  assert.deepEqual(numericSeries(["1", "P", "20", "3"], columns, ["id", "city", "amount", "qty"], kinds), [1, 20, 3]);
  assert.deepEqual(numericSeries(["1", "P", "bad", "x"], columns, ["amount", "qty"], new Map([["amount", "number"], ["qty", "int"]])), []);
});

test("points scale to the box and label the direction", () => {
  assert.equal(sparklinePoints([]), "");
  assert.equal(sparklinePoints([5]), "0,6");
  assert.equal(sparklinePoints([0, 10], 40, 12), "0.0,12.0 40.0,0.0");
  assert.equal(sparklineLabel([1, 9]), "趋势：2 列 · 上行");
  assert.equal(sparklineLabel([9, 1]), "趋势：2 列 · 下行");
  assert.equal(sparklineLabel([1]), "趋势：数值不足");
});
