// 值来自数据时不能裁空白：`city= paris` 与 `city=paris` 是两组不同的行（实测：裁掉后筛到的是另一组）。
import test from "node:test";
import assert from "node:assert/strict";
import { valueClause } from "../src/lib/columnmenu.ts";
import { buildClause } from "../src/lib/filters.ts";

test("values are trimmed by default, matching how the backend parses them", () => {
  // 后端 `crates/core/src/filter.rs` 在解析条件时也会 trim；两边口径必须一致，否则前端以为筛了 A 组、后端筛的是 B 组。
  assert.equal(buildClause("city", "=", "  paris  "), "city=paris");
  assert.equal(valueClause("city", " paris"), "city=paris");
});

test("the flag exists for a future backend that compares verbatim", () => {
  assert.equal(buildClause("city", "=", " paris", true), "city= paris");
});
