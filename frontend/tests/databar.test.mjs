// Data bars: sample max/min, percent of the bar, non-numbers produce no bar.
import test from "node:test";
import assert from "node:assert/strict";
import { barPercent, scaleFor, scalesFrom } from "../src/lib/databar.ts";

test("the scale comes from numeric sample values only", () => {
  const scale = scaleFor("amount", ["10", " 500 ", "", "not-a-number", "1,000"]);
  assert.deepEqual(scale, { column: "amount", max: 1000, min: 10 });
  assert.equal(scaleFor("empty", ["", "x"]), null);
});

test("the bar is a 0–100 percent of the min–max span", () => {
  const scale = { column: "amount", max: 100, min: 0 };
  assert.equal(barPercent("0", scale), 0);
  assert.equal(barPercent("50", scale), 50);
  assert.equal(barPercent("100", scale), 100);
  assert.equal(barPercent("250", scale), 100, "clamped at the top");
  assert.equal(barPercent("", scale), null);
  assert.equal(barPercent("nope", scale), null);
});

test("a flat column fills every bar and misses are skipped", () => {
  assert.equal(barPercent("7", { column: "x", max: 7, min: 7 }), 100);
  const scales = scalesFrom(["a", "b"], [["1", "text"], ["3", ""]]);
  assert.deepEqual(scales, [{ column: "a", max: 3, min: 1 }]);
});
