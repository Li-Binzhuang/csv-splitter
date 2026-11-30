// Comment export: header, row count, escaping and filename.
import test from "node:test";
import assert from "node:assert/strict";
import { buildCommentCsv, commentCsvName } from "../src/lib/commentcsv.ts";

test("one data row per note and proper CSV escaping", () => {
  const entries = [
    { address: "A2", row: 0, col: 0, text: "plain" },
    { address: "B3", row: 1, col: 1, text: 'has, "quotes"\nand newline' },
  ];
  const csv = buildCommentCsv(entries, ["city", "amount"]);
  const lines = csv.split("\r\n");
  assert.equal(lines.length, 3);
  assert.equal(lines[0], "地址,列,行号,批注");
  assert.equal(lines[1], "A2,city,1,plain");
  assert.match(lines[2], /^B3,amount,2,"has, ""quotes""/);
  assert.equal(commentCsvName("data/orders.csv"), "orders-comments.csv");
  assert.equal(commentCsvName(""), "sheet-comments.csv");
});
