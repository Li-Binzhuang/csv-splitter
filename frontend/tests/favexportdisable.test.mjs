// Export button gating for saved filter sets.
import test from "node:test";
import assert from "node:assert/strict";
import { canExportFavs, disabledExportCount, exportDisabledTitle, exportTitle } from "../src/lib/favexportdisable.ts";

test("empty favourites disable export", () => {
  assert.equal(canExportFavs(0), false);
  assert.equal(canExportFavs(2), true);
  assert.equal(disabledExportCount(0), 1);
  assert.equal(disabledExportCount(1), 0);
  assert.match(exportDisabledTitle(0), /没有可导出/);
});

test("enabled export title names count and file", () => {
  assert.equal(exportTitle(2, "f.json"), "导出 2 条收藏到 f.json");
  assert.equal(exportTitle(0, "f.json"), "没有可导出的收藏");
});
