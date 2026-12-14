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

// 回退前要能点名：不是「6 格」，而是「A6、A7、A8」。
import { affectedAddresses, addressSentence, columnLetter } from "../src/lib/editlog.ts";

test("列名转成 Excel 的列字母", () => {
  assert.equal(columnLetter(0), "A");
  assert.equal(columnLetter(25), "Z");
  assert.equal(columnLetter(26), "AA");
});

test("回退会动到哪些格子，名字列出来", () => {
  const rows = historyRows([
    { tag: "set", description: "set row 2 'amount' = '1002'" },
    { tag: "set", description: "set row 6 'amount' = '1006'" },
    { tag: "set", description: "set row 7 'amount' = '1007'" },
  ]);
  const columns = ["order_id", "customer_id", "amount", "note"];
  const affected = affectedAddresses(rows, 2, columns);
  assert.deepEqual(affected.addresses, ["C6", "C7"], "amount 是第 3 列 = C");
  assert.equal(affected.more, 0);
  assert.equal(addressSentence(affected.addresses, affected.more), "C6、C7");
});

test("超过 6 处就用「…共 N 处」收尾", () => {
  const rows = historyRows(
    Array.from({ length: 10 }, (_, index) => ({ tag: "set", description: `set row ${index + 2} 'note' = 'x' }` })),
  );
  const affected = affectedAddresses(rows, 1, ["order_id", "customer_id", "amount", "note"]);
  assert.equal(affected.addresses.length, 6);
  assert.equal(affected.more, 4);
  assert.match(addressSentence(affected.addresses, affected.more), /…共 10 处/);
});
