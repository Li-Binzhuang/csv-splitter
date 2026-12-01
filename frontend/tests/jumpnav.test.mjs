// Jump history: dedupe, cap and labels.
import test from "node:test";
import assert from "node:assert/strict";
import { clearJump, clearJumpNotice, jumpLabel, jumpSummary, pushJump, JUMP_HISTORY_LIMIT } from "../src/lib/jumpnav.ts";

test("jump history records one entry per visited row", () => {
  let history = [];
  for (const row of [41, 99, 41, 5]) history = pushJump(history, row);
  assert.deepEqual(history.map((entry) => entry.row), [99, 41, 5]);
  assert.equal(jumpLabel(history[2]), "行 6");
  assert.equal(jumpSummary(history), "最近 3 次跳转");
  for (let index = 0; index < 10; index += 1) history = pushJump(history, index);
  assert.equal(history.length, JUMP_HISTORY_LIMIT);
});

test("jump history can be cleared", () => {
  let history = [];
  for (const row of [0, 4, 9]) history = pushJump(history, row);
  assert.equal(history.length, 3);
  assert.equal(clearJumpNotice(history.length), "已清除 3 条跳转记录");
  assert.deepEqual(clearJump(history), []);
  assert.equal(jumpSummary(clearJump(history)), "无跳转记录");
});
