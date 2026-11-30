// Export cap: allowed values, labels and the truncation warning.
import test from "node:test";
import assert from "node:assert/strict";
import {
  capWarning,
  DEFAULT_EXPORT_LIMIT,
  exportLimitLabel,
  normalizeExportLimit,
} from "../src/lib/exportlimit.ts";

test("only the advertised caps survive normalisation", () => {
  assert.equal(normalizeExportLimit(1000), 1000);
  assert.equal(normalizeExportLimit("10000"), 10000);
  assert.equal(normalizeExportLimit(5000), DEFAULT_EXPORT_LIMIT);
  assert.equal(normalizeExportLimit(null), DEFAULT_EXPORT_LIMIT);
});

test("the label says the cap in readable numbers", () => {
  assert.equal(exportLimitLabel(1000), "最多 1,000 行");
  assert.equal(exportLimitLabel(100000), "最多 100,000 行");
});

test("a filter larger than the cap warns before the download", () => {
  assert.match(capWarning(625000, 10000), /625,000 行.*10,000 行/);
  assert.equal(capWarning(20, 100000), "");
  assert.equal(capWarning(null, 1000), "");
});
