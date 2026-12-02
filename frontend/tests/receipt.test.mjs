// The notice, the activity panel and the journal must tell the same story.
import test from "node:test";
import assert from "node:assert/strict";
import { receiptAgrees, writeReceipt } from "../src/lib/receipt.ts";

const facts = { label: "删除第 3 行", rowsBefore: 20120, rowsAfter: 20119, applied: 1, journalCount: 7 };

test("all three strings are built from the same numbers", () => {
  const receipt = writeReceipt(facts);
  assert.match(receipt.notice, /20,120 → 20,119 行/);
  assert.match(receipt.notice, /1 处改动/);
  assert.match(receipt.activity, /−1 行/);
  assert.match(receipt.journal, /7 条/);
  assert.equal(receiptAgrees(receipt, 20120, 20119), true);
});

test("a row count that does not change says so, instead of printing +0", () => {
  const receipt = writeReceipt({ ...facts, rowsAfter: 20120, applied: 1 });
  assert.match(receipt.activity, /行数不变/);
  assert.ok(!receipt.activity.includes("+0"), receipt.activity);
});

test("an insertion is shown with a plus", () => {
  const receipt = writeReceipt({ ...facts, label: "在第 4 行上方插入空行", rowsBefore: 10, rowsAfter: 11, applied: 1 });
  assert.match(receipt.activity, /\+1 行/);
});

test("a receipt that lost its numbers is caught", () => {
  const receipt = writeReceipt(facts);
  assert.equal(receiptAgrees(receipt, 20, 19), false);
});
