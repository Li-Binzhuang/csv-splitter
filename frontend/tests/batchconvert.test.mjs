// 批量 + 不可逆 = 事故：目标路径、重名、失败原因都要说清楚。
import test from "node:test";
import assert from "node:assert/strict";
import { batchTargets, batchDirName, batchFailureReason, batchSummary, batchRunDir } from "../src/lib/batchconvert.ts";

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

test("开跑时定下的目录名，转换中不再变（否则界面写的那串找不到文件）", () => {
  const first = new Date("2026-12-14T09:05:07");
  const frozen = batchRunDir(null, first);
  assert.match(frozen, /^utf8-20261214-090507$/);
  // 一秒钟后每刷新一次界面都可能算一次：冻结值必须原样返回。
  assert.equal(batchRunDir(frozen, new Date("2026-12-14T09:05:08")), frozen);
  assert.equal(batchRunDir(frozen, new Date("2026-12-14T09:09:59")), frozen);
  // 下一次体检才算新目录，两次跑不会写进同一个文件夹。
  const second = batchRunDir(null, new Date("2026-12-14T09:05:08"));
  assert.notEqual(second, frozen);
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
