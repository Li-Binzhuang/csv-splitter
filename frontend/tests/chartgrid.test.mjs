// Chart grid preference: parse/serialize, tick positions and label.
import test from "node:test";
import assert from "node:assert/strict";
import { CHART_GRID_KEY, gridLabel, gridTicks, parseGrid, serializeGrid } from "../src/lib/chartgrid.ts";

test("grid toggle persists and yields even tick positions", () => {
  assert.equal(parseGrid(null), true);
  assert.equal(parseGrid("off"), false);
  assert.equal(parseGrid("false"), false);
  assert.equal(parseGrid("on"), true);
  assert.equal(serializeGrid(false), "off");
  const ticks = gridTicks(100, 3);
  assert.deepEqual(ticks, [25, 50, 75]);
  assert.deepEqual(gridTicks(0, 3), []);
  assert.equal(gridLabel(true), "隐藏网格线");
  assert.equal(gridLabel(false), "显示网格线");
  assert.equal(CHART_GRID_KEY, "csvx.chartgrid.v1");
});
