// Comment Markdown: header/rule plus one row per note, escaping.
import test from "node:test";
import assert from "node:assert/strict";
import { buildCommentMarkdown, commentMdName, commentMdSummary } from "../src/lib/commentmd.ts";

test("comment markdown keeps one row per note", () => {
  const entries = [
    { address: "B3", row: 2, col: 1, text: "金额待核" },
    { address: "A1", row: 0, col: 0, text: "x|y" },
  ];
  const md = buildCommentMarkdown(entries, ["id", "amount"]);
  const lines = md.split("\n");
  assert.equal(lines.length, 4);
  assert.equal(lines[0], "| 地址 | 列 | 行号 | 批注 |");
  assert.equal(lines[2], "| B3 | amount | 3 | 金额待核 |");
  assert.equal(lines[3], "| A1 | id |  | x\\|y |");
  assert.equal(commentMdSummary(2), "2 条批注");
  assert.equal(commentMdName("data/orders.csv"), "orders-comments.md");
});
