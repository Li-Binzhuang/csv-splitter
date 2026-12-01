// Pivot result → PNG: the picture has one bar per result row, and the exported
// file reports the canvas size the chart was built at.
import test from "node:test";
import assert from "node:assert/strict";
import {
  PIVOT_CHART_SIZE,
  numericCell,
  pivotChartName,
  pivotChartPixelLabel,
  pivotChartPoints,
  pivotChartSvg,
  pointLabel,
} from "../src/lib/pivotchart.ts";

const columns = ["city", "sum(amount)"];
const rows = [
  ["CDMX", "181344992"],
  ["Puebla", "179700480"],
  ["Tijuana", "176863423"],
];

// Acceptance for area EY: the exported figure has one bar per result row.
test("the chart has one bar per result row", () => {
  const points = pivotChartPoints(columns, rows);
  assert.equal(points.length, rows.length);
  const svg = pivotChartSvg(points, { title: "按城市汇总金额" });
  assert.match(svg, new RegExp(`data-bars="${rows.length}"`));
  assert.equal((svg.match(/<rect /g) ?? []).length - 1, rows.length, "背景矩形之外每个点一根柱");
});

test("the exported canvas is the declared size", () => {
  const svg = pivotChartSvg(pivotChartPoints(columns, rows));
  assert.match(svg, /width="620"/);
  assert.match(svg, /height="260"/);
  assert.match(svg, /viewBox="0 0 620 260"/);
  assert.equal(pivotChartPixelLabel(), "1240×520", "2x raster for print");
  assert.equal(PIVOT_CHART_SIZE.width * 2, 1240);
});

test("the last numeric column is the value, the first column is the label", () => {
  const points = pivotChartPoints(["city", "count", "sum(amount)"], [["CDMX", "42", "1234.5"]]);
  assert.deepEqual(points, [{ label: "CDMX", value: 1234.5 }]);
});

test("rows without a number are skipped instead of drawn as zero", () => {
  const points = pivotChartPoints(columns, [["CDMX", "100"], ["Puebla", ""], ["Tijuana", "n/a"]]);
  assert.deepEqual(points, [{ label: "CDMX", value: 100 }]);
  assert.equal(pivotChartPoints([], rows).length, 0, "no columns, no points");
  assert.equal(pivotChartPoints(columns, []).length, 0, "no rows, no points");
});

test("thousands separators in the table do not break the value", () => {
  assert.equal(numericCell("1,234,567"), 1234567);
  assert.equal(numericCell(" -12.5 "), -12.5);
  assert.equal(numericCell(""), null);
  assert.equal(numericCell("abc"), null);
  assert.equal(pointLabel(1234567), "1,234,567");
  assert.equal(pointLabel(12.5), "12.50");
});

test("the file name follows the shared export template", () => {
  assert.equal(pivotChartName("data/orders.csv", "按城市汇总金额"), "按城市汇总金额.png");
  assert.equal(pivotChartName("orders.csv", ""), "orders.png", "empty title falls back to the sheet stem");
  assert.equal(pivotChartName("orders.csv", "a/b:c"), "a-b-c.png", "path separators are stripped");
});

test("an empty result still produces a valid, empty chart", () => {
  const svg = pivotChartSvg([], { title: "空" });
  assert.match(svg, /data-bars="0"/);
  assert.match(svg, /<\/svg>$/);
  assert.equal((svg.match(/<rect /g) ?? []).length, 1, "only the background");
});
