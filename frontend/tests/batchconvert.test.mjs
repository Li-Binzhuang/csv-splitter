// 批量 + 不可逆 = 事故：目标路径、重名、失败原因都要说清楚。
import test from "node:test";
import assert from "node:assert/strict";
import { batchTargets, batchDirName, batchFailureReason, batchSummary } from "../src/lib/batchconvert.ts";

test("目标都在新目录里，绝不原地写", () => {
  const tasks = batchTargets(["a.csv", "sub/b.csv"], "utf8-20261214-120000");
  assert.deepEqual(tasks.map((t) => t.out), [
    "utf8-20261214-120000/a.csv",
    "utf8-20261214-120000/b.csv",
  ]);
  assert.ok(tasks.every((t) => t.out !== t.path), "目标不能等于源");
});

test("同名不同目录会被拦下，并说撞了谁", () => {
  const tasks = batchTargets(["x/a.csv", "y/a.csv"], "out");
  assert.equal(tasks[0].blocked, undefined);
  assert.match(tasks[1].blocked, /x\/a\.csv/);
  assert.match(tasks[1].blocked, /撞/);
});

test("目录名带时间戳，连跑两次不打架", () => {
  const a = batchDirName(new Date("2026-12-14T09:05:07"));
  const b = batchDirName(new Date("2026-12-14T09:05:08"));
  assert.match(a, /^utf8-20261214-090507$/);
  assert.notEqual(a, b);
});

test("失败原因翻成人话", () => {
  assert.match(batchFailureReason("unknown encoding gb18030"), /不支持这个源编码/);
  assert.match(batchFailureReason("target already exists"), /同名文件/);
  assert.match(batchFailureReason("No space left on device"), /磁盘空间不足/);
  assert.match(batchFailureReason(""), /没有给出原因/);
  assert.equal(batchFailureReason("permission denied"), "permission denied", "不认识的照原样抛出");
});

test("汇总说清几张没成", () => {
  assert.equal(batchSummary([]), "还没有开始");
  const ok = [{ path: "a", out: "o/a", ok: true, message: "" }];
  assert.equal(batchSummary(ok), "1 张全部转好了");
  const mixed = [...ok, { path: "b", out: "o/b", ok: false, message: "x" }];
  assert.match(batchSummary(mixed), /1 张转好，1 张没转成/);
});

// 读不出来的表要说出原因，而且要说「表还在」，否则用户会以为它被删了。
import { unreadableReason } from "../src/lib/batchconvert.ts";

test("UTF-16 的表说出它为什么看不了，并给下一步", () => {
  const line = unreadableReason("/tmp/x/a.csv is utf-16le; random access needs an ASCII-compatible encoding (utf-8 / gbk)");
  assert.match(line, /UTF-16/);
  assert.match(line, /批量转成 UTF-8/);
  assert.match(unreadableReason(""), /没有给原因/);
});

test("界面写的那串就是文件落进去的那串，且每次跑都不重复", () => {
  // 目录名在 runBatch 里现算、并立刻写进 results 的 resultDir；这里验的是**名字本身不重复**。
  const at = new Date("2026-12-15T11:30:00");
  assert.match(batchDirName(at, 1), /^utf8-20261215-113000$/);
  assert.notEqual(batchDirName(at, 1), batchDirName(at, 2), "同一秒里连跑两次也必须不同");
});

// O45：按了停止之后，已转好的必须明说「可以保留」——用户最怕的是不知道产出算不算数。
import { batchStopSentence, keptNote } from "../src/lib/batchconvert.ts";

test("stop sentence says the finished ones stay", () => {
  assert.match(batchStopSentence(7, 13, "utf8-20261215-110000"), /转好的 7 张在 utf8-20261215-110000\/ 里/);
  assert.match(batchStopSentence(7, 13, "d"), /已完成，可保留/);
  assert.match(batchStopSentence(7, 13, "d"), /剩下 13 张没有转/);
});

test("stopping before anything finished says the new directory is empty", () => {
  assert.match(batchStopSentence(0, 20, "utf8-x"), /这张都没转/);
  assert.match(batchStopSentence(0, 20, "utf8-x"), /utf8-x\/ 里是空的/);
});

test("success lines only claim 可保留 when the run was stopped", () => {
  assert.equal(keptNote(true), "（已完成，可保留）");
  assert.equal(keptNote(false), "");
});

test("the stop sentence carries no markdown, and counts every unfinished sheet", () => {
  const sentence = batchStopSentence(4, 4, "utf8-x");
  assert.ok(!sentence.includes("**"), sentence);
  assert.match(sentence, /剩下 4 张没有转/);
});

// O46：目录名必须一次运行一个，否则同一个对话框里连跑两次会撞名（实测报「目标名撞了」）。
test("each run gets its own directory name", () => {
  const at = new Date("2026-12-15T11:30:00");
  assert.equal(batchDirName(at, 1), "utf8-20261215-113000");
  assert.equal(batchDirName(at, 2), "utf8-20261215-113000-r2");
  assert.notEqual(batchDirName(at, 1), batchDirName(at, 2));
});

test("batch conversion warns that edits are not carried over", async () => {
  const { editedWarning } = await import("../src/lib/batchconvert.ts");
  assert.equal(editedWarning(0, 5), null);
  assert.match(editedWarning(2, 5), /2 张表有未落盘的编辑/);
  assert.match(editedWarning(2, 5), /会把编辑一起写进产物/);
  assert.match(editedWarning(5, 5), /这 5 张表都有未落盘的编辑/);
  // 12-16 改了行为：转换会物化编辑，所以文案不许再说「编辑会丢」。
  for (const line of [editedWarning(2, 5), editedWarning(5, 5)]) {
    assert.ok(!line.includes("编辑会丢"), line);
  }
  for (const line of [editedWarning(2, 5), editedWarning(5, 5)]) {
    assert.ok(!line.includes("**"), line);
  }
});
