// 只分类，不删除：原文件绝不能出现在可删那一栏。
import test from "node:test";
import assert from "node:assert/strict";
import { classify, footprint, footprintSentence, formatBytes } from "../src/lib/footprint.ts";

test("原文件、sidecar、产物各归各位", () => {
  assert.equal(classify("orders.csv").bucket, "original");
  assert.equal(classify("x.csv.idx").bucket, "generated");
  assert.equal(classify("x.csv.journal").bucket, "generated");
  assert.equal(classify("x.csv.journal.redo").bucket, "generated");
  assert.equal(classify("x.csv.parquet").bucket, "generated");
  assert.equal(classify("utf8-20261215-113227/sheet-0.csv").bucket, "generated");
  assert.equal(classify("x.deduped.csv").bucket, "generated");
});

test("journal 的说明说清「删了会丢什么」", () => {
  assert.match(classify("x.csv.journal").note, /丢编辑/);
  assert.match(classify("x.csv.idx").note, /删掉只是/);
});

test("认不出来的临时文件进「不确定」，不进可删", () => {
  assert.equal(classify("weird.tmp").bucket, "unknown");
  assert.match(classify("weird.tmp").note, /先别删/);
});

test("原文件绝不计入可删，字节数只算生成物", () => {
  const summary = footprint([
    { path: "orders.csv", bytes: 1000 },
    { path: "orders.csv.idx", bytes: 40 },
    { path: "utf8-20261215-113227/sheet.csv", bytes: 900 },
  ]);
  assert.equal(summary.original, 1);
  assert.equal(summary.deletable, 2);
  assert.equal(summary.bytesGenerated, 940);
});

test("三种状态的说法", () => {
  assert.match(footprintSentence(footprint([])), /还什么都没留下/);
  assert.match(footprintSentence(footprint([{ path: "mine.csv", bytes: 1 }])), /都是你自己的/);
  assert.match(footprintSentence(footprint([{ path: "x.csv.idx", bytes: 1 }])), /由 csvx 生成/);
});

test("字节格式化", () => {
  assert.equal(formatBytes(999), "999 B");
  assert.equal(formatBytes(2048), "2.0 KB");
  assert.equal(formatBytes(5 * 1024 * 1024), "5.0 MB");
});

// 界面文案不许漏出 markdown 星号（12-15 实测漏过一次，与之前那类同一个病）。
// 只查**渲染出来的文案**：注释里的 ** 是写给维护者看的，不会出现在屏幕上。
import { readFileSync } from "node:fs";
const dialogSource = readFileSync(new URL("../src/components/FootprintDialog.tsx", import.meta.url), "utf8")
  .split("\n")
  .filter((line) => !line.trimStart().startsWith("//") && !line.trimStart().startsWith("*"))
  .join("\n");
test("the dialog copy carries no markdown asterisks", () => {
  assert.ok(!dialogSource.includes("**"), "对话框文案里出现了 **（会原样显示给用户）");
});
