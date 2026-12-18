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

// The preview used to go silently blank when the request failed; a reader cannot tell an
// empty sheet from a dead server, and neither can they fix it.
test("a failed preview says why instead of showing nothing", async () => {
  const { reportFailureText } = await import("../src/lib/reportpaths.ts");
  assert.match(reportFailureText(0, "Failed to fetch"), /连不上后端/);
  // The browser's own words stay out of the sentence: it already says what happened.
  assert.equal(reportFailureText(0, "Failed to fetch"), "生成报表失败：连不上后端");
  assert.equal(reportFailureText(0, "Load failed"), "生成报表失败：连不上后端");
  assert.match(reportFailureText(404, ""), /已经不在原处/);
  assert.match(reportFailureText(422, "unknown report spec"), /服务端不接受.*unknown report spec/);
  const serverFailure = reportFailureText(500, "internal error");
  assert.match(serverFailure, /internal error/, "the server's own words remain as the cause");
  assert.ok(!/HTTP/.test(serverFailure), "no bare status code reaches the reader");
  // A long body is trimmed to one readable line, not pasted whole.
  const long = "x".repeat(400);
  assert.ok(reportFailureText(500, long).length < 200, reportFailureText(500, long).length);
});

// A report that never comes back used to leave the panel untouched forever; now the reader
// is told the wait was given up, and why, in the same sentence style as the other failures.
test("a report that never arrives says so and says what to do", async () => {
  const { reportTimeoutText } = await import("../src/lib/reportpaths.ts");
  const text = reportTimeoutText(20);
  assert.match(text, /20 秒还没回来/);
  assert.match(text, /缩小范围/);
  // Whole seconds, no decimals leaking from a millisecond conversion.
  assert.match(reportTimeoutText(20.4), /20 秒/);
});

// The budget has to follow the work: a quality pass over five million rows measured 8.8s, so a
// flat 20s was mostly margin and mostly wrong for slower machines.
test("the report budget follows the spec's real cost", async () => {
  const { reportBudgetSeconds } = await import("../src/lib/reportpaths.ts");
  assert.equal(reportBudgetSeconds("summary"), 20);
  assert.equal(reportBudgetSeconds("" ), 20);
  assert.equal(reportBudgetSeconds("quality"), 60);
  assert.equal(reportBudgetSeconds(" Quality "), 60);
});

// A JSON body is a sentence in a box. Showing the box is how 「HTTP 400」 grew curly braces; the
// missing-file case (400, not 404) also used to miss its mapping entirely.
test("report failures read the JSON body instead of showing it", async () => {
  const { reportFailureText } = await import("../src/lib/reportpaths.ts");
  const missing = JSON.stringify({
    error: "no such file inside the served directory",
    hint: "pass path=<relative path inside the served directory>",
  });
  assert.equal(reportFailureText(400, missing), "生成报表失败：这张表已经不在原处了，刷新列表后再试");
  const badSpec = JSON.stringify({ error: 'error: unknown report section "nope"' });
  const specText = reportFailureText(422, badSpec);
  assert.match(specText, /写法服务端不接受/);
  assert.match(specText, /unknown report section/);
  assert.doesNotMatch(specText, /error:/);
  assert.doesNotMatch(specText, /\{/);
});

// The report's own furniture (title, headings) is Chinese, because the interface is; column names and
// values are not translated, because they are the data.
test("report links ask for the Chinese furniture", async () => {
  const { reportUrl } = await import("../src/lib/api.ts");
  const url = new URL(reportUrl("orders.csv", { specText: "summary", format: "html" }));
  assert.equal(url.searchParams.get("lang"), "zh");
  assert.equal(url.searchParams.get("specText"), "summary");
  const titled = new URL(reportUrl("orders.csv", { specText: "summary", format: "md", title: "月报" }));
  assert.equal(titled.searchParams.get("title"), "月报");
});
