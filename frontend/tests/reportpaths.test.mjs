// A report should not print the absolute path of the machine that made it.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { reportRoot, stripReportRoot } from "../src/lib/reportpaths.ts";

const ROOT = "/Users/someone/data/";
const HTML = `<p>source: <code>${ROOT}orders.csv</code></p><h2>Summary</h2><ul><li>rows: 20120</li></ul>`;

test("the root comes from the source line the report prints", () => {
  assert.equal(reportRoot(HTML, "orders.csv"), ROOT);
  assert.equal(reportRoot(HTML, "/orders.csv"), ROOT, "前导斜杠不影响");
});

test("only a path that truly ends with this file names the root", () => {
  assert.equal(reportRoot(`<p>source: <code>/x/other.csv</code></p>`, "orders.csv"), null);
  assert.equal(reportRoot("<p>no code here</p>", "orders.csv"), null);
  assert.equal(reportRoot(HTML, ""), null);
});

test("stripping leaves the file name and nothing above it", () => {
  const cleaned = stripReportRoot(HTML, ROOT);
  assert.ok(!cleaned.includes("/Users/"), cleaned);
  assert.match(cleaned, /<code>orders\.csv<\/code>/);
  // Every mention goes, not just the first.
  const twice = `${HTML}${HTML}`;
  assert.ok(!stripReportRoot(twice, ROOT).includes("/Users/"));
});

test("without a root the html is untouched", () => {
  assert.equal(stripReportRoot(HTML, null), HTML);
});

test("the panel renders the cleaned copy, not the raw response", () => {
  const body = readFileSync(new URL("../src/components/ReportPanel.tsx", import.meta.url), "utf8");
  assert.ok(body.includes("stripReportRoot"), "面板必须过一遍 stripReportRoot");
  assert.ok(body.includes("srcDoc"), "清理过的 HTML 用 srcDoc 渲染");
});
