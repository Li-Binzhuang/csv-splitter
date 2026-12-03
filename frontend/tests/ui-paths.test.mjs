// A UI that prints `/Users/someone/data/orders.csv` tells the reader about a machine they
// cannot see. The report panel had exactly this (fixed in R1567); this guard keeps the next
// one from shipping: no component may render an absolute path, and no component may print
// the served root it was given.
import test from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

function tsxFiles(dir) {
  const out = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.isDirectory()) out.push(...tsxFiles(join(dir, entry.name)));
    else if (entry.name.endsWith(".tsx")) out.push(join(dir, entry.name));
  }
  return out;
}

const root = new URL("../src/", import.meta.url).pathname;

test("no component hard-codes a home-directory path", () => {
  const offenders = [];
  for (const file of tsxFiles(root)) {
    const body = readFileSync(file, "utf8");
    for (const match of body.matchAll(/["'`](\/(?:Users|home|tmp|opt|var)\/[^"'`\s]*)["'`]/g)) {
      offenders.push(`${file.slice(root.length)}: ${match[1]}`);
    }
  }
  assert.deepEqual(offenders, []);
});

test("the panels that show backend text route it through the path cleaner", () => {
  // /report hands back HTML with an absolute source line; anything else that renders
  // backend prose (a title, a message) must not grow the same habit silently.
  const report = readFileSync(join(root, "components/ReportPanel.tsx"), "utf8");
  assert.ok(report.includes("stripReportRoot"), "报表必须清理路径");
  assert.ok(report.includes("srcDoc"), "清理后的 HTML 用 srcDoc 渲染，不走原 src");
});

test("the cleaner keeps a real relative path intact", async () => {
  const { reportRoot, stripReportRoot } = await import("../src/lib/reportpaths.ts");
  const html = '<code>/Users/someone/data/sales/orders.csv</code>';
  const cleaned = stripReportRoot(html, reportRoot(html, "sales/orders.csv"));
  assert.match(cleaned, /<code>sales\/orders\.csv<\/code>/, "子目录里的相对路径要保留");
});
