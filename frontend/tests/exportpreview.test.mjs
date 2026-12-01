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
