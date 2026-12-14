// 目录里十几张表，先处理哪三张 —— 排序规则必须能解释，否则用户不知道该信谁。
import test from "node:test";
import assert from "node:assert/strict";
import { rankSheets, folderSummary, firstThree, verdictFor, verdictLabel } from "../src/lib/folderhealth.ts";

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
