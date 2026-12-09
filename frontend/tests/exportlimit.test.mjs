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
  assert.equal(exportLimitLabel(1000), "单个文件最多 1,000 行");
  assert.equal(exportLimitLabel(100000), "单个文件最多 100,000 行");
});

test("a filter larger than the cap warns before the download", () => {
  assert.match(capWarning(625000, 10000), /625,000 行.*10,000 行/);
  assert.equal(capWarning(20, 100000), "");
  assert.equal(capWarning(null, 1000), "");
});

// The volume size is a preference: re-picking it every morning is friction, and an
// unreadable stored value must not break the dialog.
test("the chosen volume size survives a reload", async () => {
  const { loadPartLimit, savePartLimit, DEFAULT_PART_LIMIT } = await import("../src/lib/exportlimit.ts");
  const memory = new Map();
  const storage = {
    getItem: (key) => (memory.has(key) ? memory.get(key) : null),
    setItem: (key, value) => memory.set(key, value),
  };
  assert.equal(loadPartLimit(storage), DEFAULT_PART_LIMIT, "nothing stored → the default");
  assert.equal(savePartLimit(storage, 500_000), 500_000);
  assert.equal(loadPartLimit(storage), 500_000, "the stored choice comes back");
  assert.equal(savePartLimit(storage, 123_456), DEFAULT_PART_LIMIT, "an unknown size is normalised");
  assert.equal(loadPartLimit(storage), DEFAULT_PART_LIMIT);
  // A throwing storage (private mode, quota) must not take the dialog down with it.
  const broken = { getItem() { throw new Error("blocked"); }, setItem() { throw new Error("blocked"); } };
  assert.equal(loadPartLimit(broken), DEFAULT_PART_LIMIT);
  assert.equal(savePartLimit(broken, 200_000), 200_000);
});
