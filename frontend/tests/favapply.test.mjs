// Applying a filter favourite reports clauses and matched count.
import test from "node:test";
import assert from "node:assert/strict";
import { favApplyCount, favApplyNotice } from "../src/lib/favapply.ts";

test("apply notice includes clause count and matched rows", () => {
  const fav = { name: "CDMX 大单", path: "orders.csv", clauses: ["city=CDMX", "amount>=1000"], mode: "all" };
  assert.equal(favApplyNotice(fav, 42), "已套用筛选「CDMX 大单」：2 条 · 全部 · matched 42");
  assert.equal(favApplyNotice(fav, null), "已套用筛选「CDMX 大单」：2 条 · 全部");
  assert.equal(favApplyCount(["a"]), 1);
});
