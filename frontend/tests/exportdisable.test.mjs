// Export gating: one disabled state when no columns are picked.
import test from "node:test";
import assert from "node:assert/strict";
import { canExport, disabledExportCount, exportDisabledReason } from "../src/lib/exportdisable.ts";

test("export is disabled without a picked column", () => {
  assert.equal(canExport([]), false);
  assert.equal(canExport(["id"]), true);
  assert.equal(exportDisabledReason(["id", "city"], []), "至少勾选一列才能导出");
  assert.equal(exportDisabledReason([], []), "这张表没有可导出的列");
  assert.equal(exportDisabledReason(["id"], ["id"]), "");
  assert.equal(disabledExportCount([]), 1);
  assert.equal(disabledExportCount(["id"]), 0);
});
