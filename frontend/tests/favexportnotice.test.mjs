// Export feedback reports the exact number of exported sets.
import test from "node:test";
import assert from "node:assert/strict";
import { favExportCount, favExportNotice } from "../src/lib/favexportnotice.ts";

test("export notice names count and file", () => {
  assert.equal(favExportNotice(2, "f.json"), "已导出 2 条收藏到 f.json");
  assert.equal(favExportNotice(0, "f.json"), "没有可导出的收藏");
  assert.equal(favExportCount(["a", "b"]), 2);
});
