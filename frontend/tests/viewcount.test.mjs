// Named-view count labels equal the saved list length.
import test from "node:test";
import assert from "node:assert/strict";
import { viewCountLine, viewOptionCount, viewSelectLabel } from "../src/lib/viewcount.ts";

test("view count labels match saved views", () => {
  assert.equal(viewCountLine(2), "2 个已保存视图");
  assert.equal(viewCountLine(0), "无已保存视图");
  assert.equal(viewSelectLabel(2), "选择已保存视图（2）");
  assert.equal(viewSelectLabel(0), "无保存视图");
  assert.equal(viewOptionCount(["a", "b"]), 2);
});
