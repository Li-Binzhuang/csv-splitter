// 交出去的这段话要能独立看懂：表名、行数、几条、每条指哪一列，以及「没查什么」——截图和口述都做不到这些。
import test from "node:test";
import assert from "node:assert/strict";
import { healthReport, healthReportCopied } from "../src/lib/healthreport.ts";

const finding = (kind, line, column) => ({ kind, line, column, row: null, weight: 1 });

test("a report names the sheet, the size and every finding", () => {
  const text = healthReport({
    sheet: "messy.csv",
    rows: 30,
    findings: [
      finding("ragged", "10 行和表头的列数不一致（各列合计 10 处）", "note"),
      finding("text-number", "「amount」有 15 格是「像数字的文本」（抽样 30 行）——合计会算不出来", "amount"),
    ],
  });
  assert.match(text, /^「messy\.csv」30 行，体检发现 2 处问题：/);
  assert.match(text, /1\. 10 行和表头的列数不一致/);
  assert.match(text, /2\. 「amount」有 15 格是「像数字的文本」/);
  assert.match(text, /未检查：日期写法混杂/, "没查的也要跟着走，否则对方以为都查过了");
});

test("a clean sheet still produces a sentence worth pasting", () => {
  const text = healthReport({ sheet: "ok.csv", rows: 1200, findings: [] });
  assert.match(text, /「ok\.csv」1,200 行，体检没发现问题/);
});

test("copy feedback says what was copied", () => {
  assert.equal(healthReportCopied(3, "messy.csv"), "已复制「messy.csv」的体检结论（3 处问题）");
  assert.match(healthReportCopied(0, "ok.csv"), /没问题/);
});
