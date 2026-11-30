// Type badges: numbers, dates, text and booleans get distinct labels.
import test from "node:test";
import assert from "node:assert/strict";
import { badgeTitle, typeBadge, typeCopyLabel, typeCopyText } from "../src/lib/coltype.ts";

test("numeric-ish kinds share the number badge", () => {
  for (const kind of ["number", "numeric", "integer", "float", "Number"]) {
    assert.equal(typeBadge(kind).short, "数");
  }
  assert.equal(typeBadge("number").tone, "number");
});

test("dates, booleans and everything else get their own badge", () => {
  assert.equal(typeBadge("date").short, "日");
  assert.equal(typeBadge("datetime").short, "日");
  assert.equal(typeBadge("boolean").short, "是");
  assert.equal(typeBadge(undefined).short, "文");
  assert.equal(typeBadge("weird").short, "文");
});

test("the tooltip names the column and what the type enables", () => {
  assert.equal(badgeTitle("amount", "number"), "amount · 数字列：可做求和/均值/比较");
});

test("the type copies as column<TAB>badge<TAB>meaning", () => {
  assert.equal(typeCopyText("amount", "number"), "amount\t数\t数字列：可做求和/均值/比较");
  assert.equal(typeCopyText("ts", "date"), "ts\t日\t日期列：可按时间排序/筛选");
  assert.equal(typeCopyLabel("text"), "复制数据类型（文）");
});
