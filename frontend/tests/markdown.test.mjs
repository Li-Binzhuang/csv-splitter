// Markdown table: header/rule, escaping and row count.
import test from "node:test";
import assert from "node:assert/strict";
import { markdownSummary, markdownTable } from "../src/lib/markdown.ts";

test("markdown table keeps one row per input row", () => {
  const table = markdownTable(["city", "note"], [["A", "x|y"], ["B", "line1\nline2"]]);
  const lines = table.split("\n");
  assert.equal(lines.length, 4);
  assert.equal(lines[0], "| city | note |");
  assert.equal(lines[1], "| --- | --- |");
  assert.equal(lines[2], "| A | x\\|y |");
  assert.equal(lines[3], "| B | line1<br>line2 |");
  assert.equal(markdownSummary(2, 2), "已复制 Markdown 表：2 行 · 2 列");
});
