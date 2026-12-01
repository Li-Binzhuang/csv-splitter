// Export button gating for saved filter sets.
import test from "node:test";
import assert from "node:assert/strict";
import { canExportFavs, disabledExportCount, exportDisabledTitle } from "../src/lib/favexportdisable.ts";

test("empty favourites disable export", () => {
  assert.equal(canExportFavs(0), false);
  assert.equal(canExportFavs(2), true);
  assert.equal(disabledExportCount(0), 1);
  assert.equal(disabledExportCount(1), 0);
  assert.match(exportDisabledTitle(0), /没有可导出/);
});
