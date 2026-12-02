// What a tab says about the sheet behind it.
import test from "node:test";
import assert from "node:assert/strict";
import { tabLabelWidth, tabMark } from "../src/lib/tabmarks.ts";

const plain = { where: "", order: "", journalCount: 0, staged: 0 };

test("a plain tab says nothing", () => {
  assert.deepEqual(tabMark(plain), { label: "", title: "", staged: 0 });
});

test("a filter and an edit both show, filter first", () => {
  const mark = tabMark({ where: "city=CDMX", order: "", journalCount: 2, staged: 0 });
  assert.equal(mark.label, "筛选 · 已改 2");
  assert.match(mark.title, /有筛选条件/);
  assert.match(mark.title, /已经写入 2 处改动/);
});

test("uncommitted edits are called out separately from written ones", () => {
  const mark = tabMark({ where: "", order: "", journalCount: 0, staged: 3 });
  assert.equal(mark.label, "待提交 3");
  assert.match(mark.title, /3 处改动还没提交/);
});

test("sorting alone is worth a mark, because it changes what you see", () => {
  assert.equal(tabMark({ ...plain, order: "amount:desc" }).label, "排序");
});

test("a marked tab gets room for its label", () => {
  const mark = tabMark({ ...plain, where: "x=1" });
  assert.ok(tabLabelWidth("big.csv", mark) > tabLabelWidth("big.csv", tabMark(plain)));
});
