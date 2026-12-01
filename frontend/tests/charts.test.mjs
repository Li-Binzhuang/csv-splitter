// Chart specs: parse/serialise, defaults, ids and summaries.
import test from "node:test";
import assert from "node:assert/strict";
import {
  chartKindLabel,
  chartSummary,
  chartY,
  lineY,
  parseChartLines,
  nextChartId,
  parseCharts,
  serializeCharts,
} from "../src/lib/charts.ts";

const base = {
  id: "chart-1",
  title: "按城市销售额",
  xTitle: "城市",
  yTitle: "销售额",
  x: "city",
  y: "amount",
  agg: "sum",
  kind: "bar",
  theme: "default",
};

test("specs round-trip and unknown junk is dropped", () => {
  assert.deepEqual(parseCharts(serializeCharts([base])), [base]);
  assert.deepEqual(parseCharts("not json"), []);
  assert.deepEqual(parseCharts('[{"id":1}]'), []);
  const legacy = parseCharts(JSON.stringify([{ ...base, xTitle: undefined, yTitle: undefined }]));
  assert.equal(legacy[0].xTitle, "city");
  assert.equal(legacy[0].yTitle, "amount");
});

test("reference lines parse to a bounded unique list", () => {
  assert.deepEqual(parseChartLines("10, 20; 20 5"), [5, 10, 20]);
  assert.deepEqual(parseChartLines("bad"), []);
  assert.equal(lineY(10, 10, 18, 158), 18);
});

test("ids never collide and summaries are human-readable", () => {
  assert.equal(nextChartId([]), "chart-1");
  assert.equal(nextChartId([base, { ...base, id: "chart-2" }]), "chart-3");
  assert.equal(chartY(base), "amount:sum");
  assert.equal(chartKindLabel("pie"), "饼图");
  assert.equal(chartSummary(base), "柱状图 · city → amount:sum");
});
