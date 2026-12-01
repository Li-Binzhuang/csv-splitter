// Chart legend: one item per series, colors and count.
import test from "node:test";
import assert from "node:assert/strict";
import { legendCount, legendItems, legendSummary } from "../src/lib/chartlegend.ts";

test("legend has one item per series", () => {
  const items = legendItems([{ name: "销售额" }, { name: "" }], ["#1", "#2"]);
  assert.equal(items.length, 2);
  assert.deepEqual(items[0], { name: "销售额", color: "#1" });
  assert.equal(items[1].name, "系列 2");
  assert.equal(legendCount([{ name: "a" }, { name: "b" }]), 2);
  assert.equal(legendSummary([{ name: "a" }, { name: "b" }]), "2 个序列");
});
