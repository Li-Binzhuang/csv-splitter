// Report PDF helper: safe title, page rule, body kept intact, filename.
import test from "node:test";
import assert from "node:assert/strict";
import { reportPdfName, wrapReportHtml } from "../src/lib/reportpdf.ts";

test("wrapper escapes the title and keeps the backend body", () => {
  const html = wrapReportHtml("<h2>Summary</h2><p>rows: 3</p>", '周报 <A&B>');
  assert.match(html, /@page \{ size: A4 portrait; margin: 16mm; \}/);
  assert.match(html, /周报 &lt;A&amp;B&gt;/);
  assert.match(html, /<h2>Summary<\/h2>/);
  assert.equal(html.split("</html>")[0].includes("<body>"), true);
  assert.equal(reportPdfName("data/orders.csv"), "orders-report.pdf");
});
