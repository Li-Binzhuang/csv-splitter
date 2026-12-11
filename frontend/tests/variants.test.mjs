// 「同一个值，写法不一样」——分组、去重、VLOOKUP 都会把它们当成不同的值，而用户看不出来。
import test from "node:test";
import assert from "node:assert/strict";
import { normalizeVariant, variantColumns } from "../src/lib/variants.ts";

test("normalisation folds spaces and fullwidth, not case", () => {
  assert.equal(normalizeVariant(" paris "), "paris");
  assert.equal(normalizeVariant("ｐａｒｉｓ"), "paris");
  assert.equal(normalizeVariant("paris   nord"), "paris nord");
  // 大小写不折叠：是否同一件事应由读者判断，替用户决定会制造假的「重复」。
  assert.equal(normalizeVariant("Paris"), "Paris");
});

test("only spellings that normalise the same count as variants", () => {
  const headers = ["city", "note"];
  const rows = [
    ["paris", "ok"],
    [" paris", "ok"],
    ["ｐａｒｉｓ", "ok"],
    ["lyon", "ok"],
    ["混合 空格", "ok"],
  ];
  const found = variantColumns(headers, rows);
  assert.equal(found.length, 1);
  assert.equal(found[0].column, "city");
  assert.equal(found[0].spellings, 3, "三种写法");
  assert.equal(found[0].rows, 3, "三行被拆开");
});

test("a single odd spelling is dirty, not a variant group", () => {
  // 只有一个带空格的值：归一化后没有第二个同伙，说明不了「同一件事被写成两种」，不算。
  assert.deepEqual(variantColumns(["city"], [[" paris"], ["lyon"]]), []);
});

test("fullwidth and spaced values in the same group report the commonest spelling", () => {
  const found = variantColumns(["city"], [[" paris"], ["ｐａｒｉｓ"], [" paris"], ["Paris"]]);
  assert.equal(found[0].value, " paris", "定位用出现最多的那个写法");
});
