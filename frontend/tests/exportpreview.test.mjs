// The export label says how many rows the file will hold before it is written.
import test from "node:test";
import assert from "node:assert/strict";
import { exportHintLabel, emptyExportWarning, exportBlockedReason } from "../src/lib/exportpreview.ts";

test("an exact count is printed as rows", () => {
  assert.equal(
    exportHintLabel("导出 CSV", { rows: 49848, exact: true, limit: 100000 }),
    "导出 CSV（49,848 行）",
  );
});

test("a truncated export says both numbers", () => {
  assert.equal(
    exportHintLabel("导出 CSV", { rows: 5000000, exact: true, limit: 100000 }),
    "导出 CSV（前 100,000 行 / 共 5,000,000 行）",
  );
});

test("a lower bound is not dressed up as an exact count", () => {
  assert.equal(
    exportHintLabel("导出 xlsx", { rows: 2000, exact: false, limit: 100000 }),
    "导出 xlsx（≥ 2,000 行，上限 100,000）",
  );
});

test("an empty view is called out in the menu itself", () => {
  assert.equal(exportHintLabel("导出 CSV", { rows: 0, exact: true, limit: 100000 }), "导出 CSV（0 行：先调整筛选）");
  assert.match(emptyExportWarning({ rows: 0, exact: true, limit: 100000 }) ?? "", /空/);
  assert.equal(emptyExportWarning({ rows: 3, exact: true, limit: 100000 }), null);
  assert.equal(emptyExportWarning(null), null);
});

test("no hint keeps the plain label", () => {
  assert.equal(exportHintLabel("导出 JSON", null), "导出 JSON");
});

test("only a known-empty view blocks the export", () => {
  assert.match(exportBlockedReason({ rows: 0, exact: true, limit: 100000 }) ?? "", /没有任何行/);
  // An unknown lower bound of zero is "we have not loaded a page yet", not "empty".
  assert.equal(exportBlockedReason({ rows: 0, exact: false, limit: 100000 }), null);
  assert.equal(exportBlockedReason({ rows: 3, exact: true, limit: 100000 }), null);
  assert.equal(exportBlockedReason(null), null);
});

test("a started export blocks a second click for a moment", async () => {
  const { canStartExport, EXPORT_GUARD_MS, exportProgressLabel } = await import("../src/lib/exportpreview.ts");
  assert.equal(canStartExport(null, 1000), true);
  assert.equal(canStartExport(1000, 1000 + EXPORT_GUARD_MS - 1), false);
  assert.equal(canStartExport(1000, 1000 + EXPORT_GUARD_MS), true);
  assert.equal(canStartExport(Number.NaN, 2000), true);
  assert.match(exportProgressLabel("CSV", 49848), /正在导出 CSV，49,848 行…/);
  assert.match(exportProgressLabel("xlsx", 0), /正在导出 xlsx…/);
});

test("a finished export says how it ended", async () => {
  const { exportDoneLabel } = await import("../src/lib/exportpreview.ts");
  assert.equal(exportDoneLabel("CSV", 200, true), "已导出 CSV，200 行");
  assert.equal(exportDoneLabel("xlsx", 200, false), "已开始下载 xlsx，200 行");
  assert.equal(exportDoneLabel("JSON", 0, true), "已导出 JSON");
});

test("an export can be repeated from a terminal", async () => {
  const { exportCommandLine } = await import("../src/lib/exportpreview.ts");
  const url = "http://127.0.0.1:8765/export?path=t.csv&where=city%3DCDMX&apply-edits=1";
  assert.equal(
    exportCommandLine(url, "t.csv"),
    'curl -o "t.csv" "http://127.0.0.1:8765/export?path=t.csv&where=city%3DCDMX&apply-edits=1"',
  );
  assert.match(exportCommandLine(url, "  "), /-o "export\.csv"/);
});
