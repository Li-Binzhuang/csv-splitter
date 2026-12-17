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
  assert.equal(exportDoneLabel("CSV", 200, true), "已导出 CSV · 200 行");
  assert.equal(exportDoneLabel("xlsx", 200, false), "已开始下载 xlsx · 200 行");
  assert.equal(exportDoneLabel("JSON", 0, true), "已导出 JSON");
});

test("a finished export names the file it wrote, so nobody has to remember it", async () => {
  const { exportDoneLabel } = await import("../src/lib/exportpreview.ts");
  assert.equal(
    exportDoneLabel("CSV", 200, true, undefined, "data.csv"),
    "已导出 CSV · 200 行 → data.csv（在浏览器的下载文件夹）",
  );
  assert.match(
    exportDoneLabel("xlsx", 5_000_000, false, undefined, "orders.xlsx"),
    /→ orders\.xlsx（在浏览器的下载文件夹）/,
    "capped exports name the file too",
  );
  // 没有文件名时保持旧文案（旧服务器/旧路径）。
  assert.equal(exportDoneLabel("CSV", 200, true), "已导出 CSV · 200 行");
});

test("a capped export says how much it did not write", async () => {
  const { exportDoneLabel } = await import("../src/lib/exportpreview.ts");
  // 5,000,000 rows, 100,000 written: the old label claimed all of them.
  assert.equal(
    exportDoneLabel("CSV", 5_000_000, false),
    "已开始下载 CSV · 前 100,000 行（共 5,000,000 行，其余 4,900,000 行未包含）",
  );
  // At or under the cap the plain count is the truth.
  assert.equal(exportDoneLabel("CSV", 100_000, true), "已导出 CSV · 100,000 行");
  assert.match(exportDoneLabel("xlsx", 625_000, true), /前 100,000 行（共 625,000 行，其余 525,000 行未包含）/);
});

test("a capped view explains where the rest went", async () => {
  const { exportCapHint } = await import("../src/lib/exportpreview.ts");
  const hint = { rows: 5_000_000, exact: true, limit: 100_000 };
  const text = exportCapHint(hint);
  assert.match(text, /另有 4,900,000 行不在文件里/);
  assert.match(text, /csvx edit export -o/);
  assert.equal(exportCapHint({ rows: 500, exact: true, limit: 100_000 }), "导出当前视图为文件");
  assert.equal(exportCapHint(null), "导出当前视图为文件");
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
