// Copy hints: one entry per copy, summary and count.
import test from "node:test";
import assert from "node:assert/strict";
import { copyCount, copyHistoryHint, copySummary, pushCopy } from "../src/lib/copyhint.ts";

test("copy feedback counts one entry per copy", () => {
  let history = [];
  for (let index = 0; index < 3; index += 1) history = pushCopy(history, { rows: 3, cols: 2 });
  assert.equal(copyCount(history), 3);
  assert.equal(copySummary({ rows: 3, cols: 2 }, 3), "已复制 3 行 × 2 列（共第 3 次）");
  assert.equal(copyHistoryHint(history), "本次会话已复制 3 次");
  assert.equal(copyHistoryHint([]), "尚未复制");
});
