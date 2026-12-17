import test from "node:test";
import assert from "node:assert/strict";
import { clampRestoredScroll, refreshStart, restoredScrollTop } from "../src/lib/gridscroll.ts";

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

// 12-18：两条规则此前各走各的——组件只夹边，于是「行没了」这条只写在测试里。合成一处后，
// 读者盯着的行不在了就回顶部，行还在就留在原地。
test("the live restore path uses the row-gone rule, not just clamping", () => {
  assert.equal(restoredScrollTop(5000, 2000, 900, 200), 0, "那张表只剩 200 行，900 行没了 → 回顶部");
  assert.equal(restoredScrollTop(5000, 2000, 150, 200), 2000, "行还在，只是表变短 → 夹到新末尾");
  assert.equal(restoredScrollTop(900, 5000, 30, 1000), 900, "数据没变 → 原地不动");
  assert.equal(restoredScrollTop(900, 5000, 0, 0), 0, "空表从头看");
});
