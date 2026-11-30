// Chart export: viewBox sizing, 2x scale, filename safety, default fallback.
import test from "node:test";
import assert from "node:assert/strict";
import { chartPngName, scaleSize, svgPixelSize } from "../src/lib/chartexport.ts";

test("pixels follow the viewBox and scale, with a fallback", () => {
  assert.deepEqual(svgPixelSize("0 0 620 210"), { width: 620, height: 210 });
  assert.deepEqual(svgPixelSize("0 0 300 120"), { width: 300, height: 120 });
  assert.deepEqual(svgPixelSize(null), { width: 620, height: 210 });
  assert.deepEqual(svgPixelSize("nope"), { width: 620, height: 210 });
  assert.deepEqual(scaleSize({ width: 620, height: 210 }, 2), { width: 1240, height: 420 });
});

test("filename uses the chart title and strips path characters", () => {
  assert.equal(chartPngName("orders.csv", "城市分布"), "城市分布.png");
  assert.equal(chartPngName("sub/orders.csv", "a/b c"), "a-b c.png");
  assert.equal(chartPngName("orders.csv", "  "), "orders.png");
});
