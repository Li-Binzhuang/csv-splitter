import test from "node:test";
import assert from "node:assert/strict";
import { historyRows, opCells, rewindImpact, rewindSentence, historyNote } from "../src/lib/editlog.ts";

test("新的一步在最上面，序号从 1 开始", () => {
  const rows = historyRows([
    { tag: "set", description: "set row 3 'amount' = '1234'" },
    { tag: "set", description: "set row 9 'amount' = '999'" },
  ]);
  assert.equal(rows[0].text, "set row 9 'amount' = '999'");
  assert.equal(rows[0].number, 2);
  assert.equal(rows[1].number, 1);
});

test("规模按格子/行数读，读不出来就算 1", () => {
  assert.equal(opCells({ tag: "insert", description: "insert 4 row(s) at 7" }), 4);
  assert.equal(opCells({ tag: "set", description: "set row 3 'amount' = 'x'" }), 1);
});

test("撤回到某条之前：步数与格数都要算出来", () => {
  const rows = historyRows([
    { tag: "set", description: "set row 1 'a' = 'x'" },
    { tag: "insert", description: "insert 3 row(s) at 5" },
    { tag: "set", description: "set row 9 'a' = 'y'" },
  ]);
  // 撤回到第 2 条之前：要退第 2、3 条（insert 3 行 + set 1 格）
  const impact = rewindImpact(rows, 2);
  assert.equal(impact.steps, 2);
  assert.equal(impact.cells, 4);
  assert.match(rewindSentence(impact.steps, impact.cells), /退回 2 步、影响 4 格/);
  assert.match(rewindSentence(0, 0), /没有可退的改动/);
});

test("三种历史长度的说法", () => {
  assert.match(historyNote(0), /还没有改动记录/);
  assert.match(historyNote(12), /共 12 条改动/);
  assert.match(historyNote(1200), /只显示最近 200 条/);
});
