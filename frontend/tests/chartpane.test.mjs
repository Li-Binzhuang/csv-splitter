// The chart strip must not be able to eat the table, and collapsing must keep the charts.
import test from "node:test";
import assert from "node:assert/strict";
import {
  CHART_DEFAULT,
  CHART_MAX,
  CHART_MIN,
  chartPaneLabel,
  clampChartHeight,
  resizeChartFromDrag,
  toggleChartPane,
} from "../src/lib/chartpane.ts";

test("height stays inside the range that leaves room for rows", () => {
  assert.equal(clampChartHeight(10), CHART_MIN);
  assert.equal(clampChartHeight(9999), CHART_MAX);
  assert.equal(clampChartHeight(300), 300);
  assert.equal(clampChartHeight(Number.NaN), CHART_DEFAULT);
});

test("dragging down makes the strip taller, dragging up makes it shorter", () => {
  assert.equal(resizeChartFromDrag(200, 60), 260);
  assert.equal(resizeChartFromDrag(200, -60), 140);
  assert.equal(resizeChartFromDrag(200, -1000), CHART_MIN);
});

test("collapsing only hides the canvas — the height is kept for when it comes back", () => {
  const open = { collapsed: false, height: 310 };
  const shut = toggleChartPane(open);
  assert.equal(shut.collapsed, true);
  assert.equal(shut.height, 310);
  assert.equal(toggleChartPane(shut).collapsed, false);
});

test("the toggle says what the click will do", () => {
  assert.equal(chartPaneLabel(false), "收起图表");
  assert.equal(chartPaneLabel(true), "展开图表");
});
