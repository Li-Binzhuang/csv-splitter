import test from "node:test";
import assert from "node:assert/strict";
import { clampRestoredScroll, refreshStart } from "../src/lib/gridscroll.ts";

test("a re-read keeps the reading position while the row still exists", () => {
  assert.equal(refreshStart(300, 1000), 300);
  assert.equal(refreshStart(999, 1000), 999);
});

test("a re-read goes back to the top when the row is gone", () => {
  assert.equal(refreshStart(300, 200), 0, "表变短了，原来的行不在了");
  assert.equal(refreshStart(0, 1000), 0);
  assert.equal(refreshStart(5, 0), 0, "空表只能从头看");
});

test("a restored position is clamped when the sheet got shorter", () => {
  assert.equal(clampRestoredScroll(5000, 2000), 2000, "表变短，最多滚到新的末尾");
  assert.equal(clampRestoredScroll(1200, 5000), 1200, "表够长就原样回去");
  assert.equal(clampRestoredScroll(1200, 0), 0, "不可滚动只能回顶部");
});
