// Chart data table: one row per data point the chart drew, and the toggle is
// remembered.
import test from "node:test";
import assert from "node:assert/strict";
import {
  CHART_TABLE_KEY,
  TABLE_ROW_LIMIT,
  loadTable,
  parseTable,
  saveTable,
  serializeTable,
  shareLabel,
  tableLabel,
  tableRows,
  tableSummary,
  valueLabel,
} from "../src/lib/charttable.ts";

const categories = ["CDMX", "Puebla", "Tijuana", "Monterrey", "Cancún"];

// Acceptance for area FD: the data table has one row per chart point.
test("the table has exactly one row per chart point", () => {
  const points = [10, 20, 5, 7.5, 0];
  const rows = tableRows(categories, points);
  assert.equal(rows.length, points.length);
  assert.deepEqual(rows.map((row) => row.category), categories);
  assert.deepEqual(rows.map((row) => row.value), points);
});

test("the row count follows the shorter of categories and points", () => {
  assert.equal(tableRows(["a", "b", "c"], [1, 2]).length, 2);
  assert.equal(tableRows(["a"], [1, 2, 3]).length, 1);
  assert.equal(tableRows([], [1, 2]).length, 0);
  assert.equal(tableRows(["a"], []).length, 0);
});

test("missing points are skipped rather than shown as zeros", () => {
  const rows = tableRows(["a", "b", "c"], [1, null, 3]);
  assert.equal(rows.length, 2);
  assert.deepEqual(rows.map((row) => row.category), ["a", "c"]);
});

test("the row limit cuts the table but the summary says so", () => {
  const many = Array.from({ length: 40 }, (_, index) => index + 1);
  const names = many.map((index) => `c${index}`);
  const rows = tableRows(names, many);
  assert.equal(rows.length, TABLE_ROW_LIMIT);
  assert.equal(tableSummary(rows.length, many.length), `数据表 ${TABLE_ROW_LIMIT} 行（共 40 点，其余略）`);
  assert.equal(tableSummary(5, 5), "数据表 5 行");
  assert.equal(tableSummary(0, 0), "没有可列出的数据点");
});

test("shares are fractions of the absolute total", () => {
  const rows = tableRows(categories, [10, 30, 60]);
  assert.equal(rows[0].share, 10 / 100);
  assert.equal(rows[2].share, 0.6);
  assert.equal(shareLabel(0.6), "60.0%");
  assert.equal(shareLabel(0), "0%");
  const negatives = tableRows(["a", "b"], [-10, 10]);
  assert.equal(negatives[0].share, 0.5, "signs do not cancel the total");
  assert.equal(tableRows(["a"], [0])[0].share, 0, "a zero total has no share");
});

test("numbers read like a table, not like floats", () => {
  assert.equal(valueLabel(89998), "89,998");
  assert.equal(valueLabel(1234.5), "1234.50");
  assert.equal(valueLabel(Number.NaN), "0");
});

test("the toggle is remembered and defaults to off", () => {
  assert.equal(parseTable(null), false);
  assert.equal(parseTable("on"), true);
  assert.equal(parseTable("off"), false);
  assert.equal(serializeTable(true), "on");
  assert.equal(serializeTable(false), "off");
  assert.equal(tableLabel(true), "隐藏数据表");
  assert.equal(tableLabel(false), "显示数据表");
  assert.equal(CHART_TABLE_KEY, "csvx.charttable.v1");
  assert.equal(loadTable(), false, "no storage in node");
  saveTable(true);
});
