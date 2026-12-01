// Named-view preview summarizes filter and sort.
import test from "node:test";
import assert from "node:assert/strict";
import { viewPreview, viewPreviewLines } from "../src/lib/viewpreview.ts";

test("view preview names filter and sort", () => {
  const view = { name: "Puebla", where: "city=Puebla", order: "amount:desc" };
  assert.equal(viewPreview(view), "筛选 city=Puebla · 排序 amount:desc");
  assert.deepEqual(viewPreviewLines(view), ["筛选：city=Puebla", "排序：amount:desc"]);
  assert.equal(viewPreview(null), "");
  assert.equal(viewPreview({ name: "x", where: "", order: "" }), "无筛选 · 无排序");
});
