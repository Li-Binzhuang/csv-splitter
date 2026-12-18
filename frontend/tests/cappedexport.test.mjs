// The silent-prefix guard: when a result exceeds the single-file cap, the file is not
// written until the reader chooses the explicitly labelled partial action.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { cappedExportRefusal } from "../src/lib/cappedexport.ts";
import { DEFAULT_EXPORT_LIMIT } from "../src/lib/exportlimit.ts";

test("a result over the cap gets numbers and an explicit partial action", () => {
  const refusal = cappedExportRefusal(2_495_000, DEFAULT_EXPORT_LIMIT);
  assert.equal(typeof refusal?.message, "string");
  assert.match(refusal.message, /2,495,000/);
  assert.match(refusal.message, /100,000/);
  assert.match(refusal.message, /分卷导出/);
  assert.equal(refusal.actionLabel, "只导出前 100,000 行");
  assert.equal(refusal.secondaryLabel, "改用分卷导出");
});

test("exactly at the cap is allowed; below it is allowed", () => {
  assert.equal(cappedExportRefusal(DEFAULT_EXPORT_LIMIT, DEFAULT_EXPORT_LIMIT), null);
  assert.equal(cappedExportRefusal(99_999, DEFAULT_EXPORT_LIMIT), null);
  assert.equal(cappedExportRefusal(null, DEFAULT_EXPORT_LIMIT), null);
});

test("one row over the cap is refused, not rounded down", () => {
  const refusal = cappedExportRefusal(DEFAULT_EXPORT_LIMIT + 1, DEFAULT_EXPORT_LIMIT);
  assert.match(refusal.message, /100,001/);
});

test("runExport calls the refusal before it can build a download URL", () => {
  const source = readFileSync(new URL("../src/components/DataTable.tsx", import.meta.url), "utf8");
  const runIndex = source.indexOf("const runExport =");
  const refusalIndex = source.indexOf("cappedExportRefusal(", runIndex);
  const urlIndex = source.indexOf("filteredExportUrl(exportScope", runIndex);
  assert.ok(runIndex >= 0, "runExport exists");
  assert.ok(refusalIndex > runIndex, "the cap check is inside runExport");
  assert.ok(urlIndex > refusalIndex, "the refusal precedes the URL/download");
  assert.match(source, /if \(limit === undefined && refusal\)/);
  assert.match(
    source,
    /setNotice\(\s*refusal\.message,\s*true,\s*\(\) => runExport\(format, encoding, EXPORT_LIMIT\),\s*refusal\.actionLabel,\s*\{\s*label: refusal\.secondaryLabel,\s*run: \(\) => setPartsOpen\(true\)\s*\},/,
  );
  assert.equal(source.includes("href={filteredExportUrl(exportScope)}"), false, "the footer CSV link cannot bypass the refusal");
  for (const format of ["xlsx", "json", "ndjson"]) {
    assert.equal(
      source.includes(`href={filteredExportUrl(exportScope, "${format}")}`),
      false,
      `the footer ${format} link cannot bypass the refusal`,
    );
  }
});
