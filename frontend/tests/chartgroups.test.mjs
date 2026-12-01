// Legend groups: one numbered group per series.
import test from "node:test";
import assert from "node:assert/strict";
import { groupCount, groupSummary, legendGroups } from "../src/lib/chartgroups.ts";

test("legend groups count equals series count", () => {
  const groups = legendGroups([{ name: "销售" }, { name: "成本" }], ["#1", "#2"], "amount:sum");
  assert.equal(groups.length, 2);
  assert.equal(groupCount([{}, {}]), 2);
  assert.equal(groups[0].index, 1);
  assert.equal(groups[0].label, "销售 · amount:sum");
  assert.equal(groupSummary([{}, {}]), "2 组图例");
});
