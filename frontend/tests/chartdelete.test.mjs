// Deleting a chart asks first, and putting it back keeps its place.
import test from "node:test";
import assert from "node:assert/strict";
import {
  deleteConfirmText,
  removeChartAt,
  restoreChart,
  undoneDeleteText,
} from "../src/lib/chartdelete.ts";

const charts = [
  { id: "c1", kind: "柱状图", x: "city", y: "qty", agg: "sum" },
  { id: "c2", kind: "折线图", x: "ts", y: "amount", agg: "mean" },
  { id: "c3", kind: "饼图", x: "note", y: "qty", agg: "sum" },
];

test("the question names the chart the user is looking at", () => {
  const text = deleteConfirmText(charts[0]);
  assert.match(text, /柱状图/);
  assert.match(text, /city → qty:sum/);
  assert.match(text, /撤销/);
});

test("removing remembers the position", () => {
  const { charts: left, removed } = removeChartAt(charts, "c2");
  assert.deepEqual(left.map((chart) => chart.id), ["c1", "c3"]);
  assert.equal(removed.index, 1);
});

test("undo puts it back where it was, not at the end", () => {
  const { charts: left, removed } = removeChartAt(charts, "c2");
  const back = restoreChart(left, removed);
  assert.deepEqual(back.map((chart) => chart.id), ["c1", "c2", "c3"]);
});

test("undo twice does not duplicate the chart", () => {
  const { charts: left, removed } = removeChartAt(charts, "c1");
  const once = restoreChart(left, removed);
  const twice = restoreChart(once, removed);
  assert.deepEqual(twice.map((chart) => chart.id), ["c1", "c2", "c3"]);
});

test("removing an unknown id changes nothing", () => {
  const { charts: left, removed } = removeChartAt(charts, "nope");
  assert.deepEqual(left.map((chart) => chart.id), ["c1", "c2", "c3"]);
  assert.equal(removed, null);
  assert.equal(undoneDeleteText(null), "");
});

test("the question uses the Chinese name, not the raw token", () => {
  const labels = { bar: "柱状图", line: "折线图", pie: "饼图" };
  const text = deleteConfirmText({ id: "c9", kind: "bar", x: "city", y: "qty", agg: "sum" }, (kind) => labels[kind] ?? kind);
  assert.match(text, /柱状图/);
  assert.ok(!text.includes("bar"), "raw token must not leak into the question");
});
