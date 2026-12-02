// "恢复这次筛选" must only appear when it can actually do what it says.
import test from "node:test";
import assert from "node:assert/strict";
import { canReplay, replayDetail, replayLabel, sameView } from "../src/lib/replay.ts";

const filterEntry = {
  kind: "filter",
  detail: "筛选 city=CDMX",
  at: 100,
  replay: { where: "city=CDMX", order: "" },
  path: "big.csv",
};

test("a filter entry on the open sheet can be replayed", () => {
  assert.equal(canReplay(filterEntry, "big.csv").ok, true);
  assert.equal(replayLabel(filterEntry), "恢复这次筛选");
  assert.match(replayDetail(filterEntry), /city=CDMX/);
});

test("an entry from another sheet refuses, and says which sheet it was", () => {
  const verdict = canReplay(filterEntry, "orders.csv");
  assert.equal(verdict.ok, false);
  assert.match(verdict.why, /big\.csv/);
  assert.equal(replayLabel({ kind: "export", detail: "导出 CSV", at: 1 }), "");
});

test("a withdrawn change is not replayed", () => {
  const withdrawn = { ...filterEntry, withdrawnAt: 200 };
  assert.equal(canReplay(withdrawn, "big.csv").ok, false);
  assert.match(canReplay(withdrawn, "big.csv").why, /撤回/);
});

test("an export entry is a record, not a view", () => {
  assert.equal(canReplay({ kind: "export", detail: "导出 CSV", at: 1 }, "big.csv").ok, false);
});

test("the current view can be recognised, so the button can say 已是这个视图", () => {
  assert.equal(sameView({ where: "city=CDMX", order: "" }, { where: "city=CDMX", order: "" }), true);
  assert.equal(sameView({ where: "city=CDMX", order: "" }, { where: "", order: "" }), false);
});
