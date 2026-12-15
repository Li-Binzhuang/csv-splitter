// 目录里十几张表，先处理哪三张 —— 排序规则必须能解释，否则用户不知道该信谁。
import test from "node:test";
import assert from "node:assert/strict";
import { rankSheets, folderSummary, firstThree, verdictFor, verdictLabel, healthLayout } from "../src/lib/folderhealth.ts";

const f = (kind, weight, line) => ({ kind, line, column: "c", row: null, weight });

test("heavier sheets come first, and ties break by rows then path", () => {
  const ranked = rankSheets([
    { path: "clean.csv", rows: 100, findings: [] },
    { path: "a-empty.csv", rows: 20, findings: [f("empty", 2, "空值多")] },
    { path: "b-ragged.csv", rows: 20, findings: [f("ragged", 3, "列数不齐")] },
    { path: "c-big.csv", rows: 5000, findings: [f("empty", 2, "空值多")] },
  ]);
  assert.deepEqual(ranked.map((s) => s.path), ["b-ragged.csv", "c-big.csv", "a-empty.csv", "clean.csv"]);
});

test("每张表只留两条摘要，多的不塞", () => {
  const ranked = rankSheets([
    { path: "x.csv", rows: 10, findings: [f("ragged", 3, "a"), f("empty", 2, "b"), f("duplicate", 1, "c")] },
  ]);
  assert.equal(ranked[0].worst.length, 2);
  assert.equal(ranked[0].score, 6, "分数是所有问题权重之和");
});

test("三档判定与中文标签", () => {
  assert.equal(verdictFor(3), "fix-first");
  assert.equal(verdictFor(2), "worth-a-look");
  assert.equal(verdictFor(0), "clean");
  assert.equal(verdictLabel("fix-first"), "先处理");
});

test("目录一句话 + 先处理哪三张", () => {
  const ranked = rankSheets([
    { path: "a.csv", rows: 10, findings: [f("ragged", 3, "x")] },
    { path: "b.csv", rows: 10, findings: [f("empty", 2, "y")] },
    { path: "c.csv", rows: 10, findings: [f("duplicate", 1, "z")] },
    { path: "d.csv", rows: 10, findings: [f("empty", 2, "w")] },
    { path: "clean.csv", rows: 10, findings: [] },
  ]);
  assert.equal(folderSummary(ranked), "5 张表，4 张要先处理？".replace("，4 张要先处理？", "，1 张要先处理，1 张没问题"));
  assert.deepEqual(firstThree(ranked), ["a.csv", "b.csv", "d.csv"]);
});

test("空目录不吹哨", () => {
  assert.deepEqual(rankSheets([]), []);
  assert.equal(folderSummary([]), "这个目录里没有表");
  assert.deepEqual(firstThree([]), []);
});

// 整个目录全是 UTF-16 时，读出来的是 0 张：那份「看不了的清单」必须照样显示，
// 否则用户只看见一个按钮，最该转码的那几张表和批量转换入口一起消失。
test("零张能读时，看不了的清单和转码入口仍然要显示", () => {
  const layout = healthLayout([], 3);
  assert.equal(layout.table, false, "没有读出来的表就没有排序表");
  assert.equal(layout.unreadable, true, "清单不能跟着一起隐藏");
  assert.match(layout.emptyNote, /3 张表一张都没读出来/);
  assert.match(layout.emptyNote, /批量转成 UTF-8/, "要指出下一步还能做什么");
});

test("有表读出来时，清单照样显示，但不加那句啰嗦话", () => {
  const layout = healthLayout([{ path: "a.csv", rows: 3, findings: [] }], 2);
  assert.equal(layout.table, true);
  assert.equal(layout.start, false, "已经看过了，不再显示「开始看」");
  assert.equal(layout.unreadable, true);
  assert.equal(layout.emptyNote, null);
});

test("还没开始看：不冒任何结论，按钮照旧", () => {
  const before = healthLayout(null, 0);
  assert.deepEqual([before.start, before.table, before.unreadable, before.emptyNote], [true, false, false, null]);
  assert.equal(before.rescanAtBottom, false);
  // 空目录：按钮仍是唯一出路；现在会明说「没有 .csv」，但**不编**那句「N 张表一张都没读出来」（O47）。
  const empty = healthLayout([], 0);
  // O48：零张能读时只有**顶部**一个重扫按钮，底部那个不出现。
  assert.deepEqual([empty.start, empty.table, empty.unreadable], [true, false, false]);
  assert.equal(empty.rescanAtBottom, false);
  assert.equal(empty.startLabel, "再看一遍");
  assert.ok(!/一张都没读出来/.test(empty.emptyNote ?? ""), "空目录不能说成「读不出来」");
});

// O47：扫完一张都没有时，必须说一句话，不能界面原样不动像按钮没反应。
test("an empty folder says there is nothing to look at", () => {
  const layout = healthLayout([], 0);
  assert.equal(layout.start, true, "顶部那个按钮要留着");
  assert.equal(layout.startLabel, "再看一遍");
  assert.equal(layout.rescanAtBottom, false, "底部那个是重复的，不能再出现");
  // 有排序表时反过来：顶部收起、底部留一个。
  const withTable = healthLayout([{ path: "a.csv", rows: 3, findings: [] }], 0);
  assert.equal(withTable.start, false);
  assert.equal(withTable.rescanAtBottom, true);
  assert.match(layout.emptyNote ?? "", /没有 \.csv 文件/);
  assert.match(layout.emptyNote ?? "", /再看一遍/);
});

test("a folder whose tables cannot be read says that instead", () => {
  const layout = healthLayout([], 2);
  assert.match(layout.emptyNote ?? "", /2 张表一张都没读出来/);
  assert.match(layout.emptyNote ?? "", /批量转成 UTF-8/);
});

test("before scanning there is no note at all", () => {
  assert.equal(healthLayout(null, 0).emptyNote, null);
});
