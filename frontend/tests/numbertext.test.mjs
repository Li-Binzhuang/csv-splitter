// 「像数字的文本」判据要窄：能确定是一个被格式化的数才算，含数字的文本不算——否则满屏噪音，等于没体检。
import test from "node:test";
import assert from "node:assert/strict";
import { looksNumericButIsText, numberTextColumns } from "../src/lib/numbertext.ts";

test("formatted numbers are caught, plain numbers are not", () => {
  for (const value of ["¥1,234.00", "1.234,00", "1 234", "1,234", "$99", "\u00a01 234", "€1.234,56"]) {
    assert.ok(looksNumericButIsText(value), `${value} 应该被抓到`);
  }
  for (const value of ["1234.00", "1234", "-5", ".5", "", "  ", "abc123", "paris", "12abc"]) {
    assert.ok(!looksNumericButIsText(value), `${JSON.stringify(value)} 不该被抓到`);
  }
});

test("counts go to the right column, and the locator value is the commonest spelling", () => {
  const headers = ["id", "amount", "city"];
  const rows = [
    ["1", "¥1,234.00", "paris"],
    ["2", "¥1,234.00", " paris"],
    ["3", "1 234", "paris"],
    ["4", "1234", "lyon"],
  ];
  const found = numberTextColumns(headers, rows);
  assert.equal(found.length, 1, "只有 amount 一列有问题");
  assert.equal(found[0].column, "amount");
  assert.equal(found[0].count, 3);
  assert.equal(found[0].value, "¥1,234.00", "定位用出现最多的那种写法");
});

test("a row wider than the header does not push its extra cell into a column", () => {
  const found = numberTextColumns(["a", "b"], [["1", "¥2", "¥3"]]);
  assert.equal(found.length, 1);
  assert.equal(found[0].column, "b");
});
