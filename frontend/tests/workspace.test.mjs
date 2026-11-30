// Workspace snapshots: parse, save/remove, filtering by sheet, summary.
import test from "node:test";
import assert from "node:assert/strict";
import {
  parseWorkspaces,
  removeWorkspace,
  saveWorkspace,
  snapshotSummary,
  snapshotsFor,
  WORKSPACE_STORE_V1,
} from "../src/lib/workspace.ts";

const snap = {
  name: "交付视图",
  path: "orders.csv",
  widths: { id: 80, city: 120 },
  frozen: ["id", "city"],
  clauses: ["city=CDMX"],
  mode: "any",
  order: ["id", "city"],
  hidden: [],
  charts: "[]",
};

test("snapshots round-trip and stay per sheet", () => {
  const map = saveWorkspace(parseWorkspaces(null), snap);
  const back = parseWorkspaces(JSON.stringify(map));
  assert.equal(back["交付视图"].name, "交付视图");
  assert.deepEqual(snapshotsFor(back, "orders.csv").map((s) => s.name), ["交付视图"]);
  assert.equal(snapshotsFor(back, "big.csv").length, 0);
  assert.deepEqual(back["交付视图"].widths, { id: 80, city: 120 });
  assert.equal(removeWorkspace(back, "交付视图")["交付视图"], undefined);
  assert.equal(parseWorkspaces("nope")["x"], undefined);
  assert.equal(WORKSPACE_STORE_V1, "csvx.workspaces.v1");
});

test("summary counts widths, frozen, filters and charts", () => {
  assert.equal(snapshotSummary(snap), "2 列宽 · 冻结 2 · 筛选 1 · 图表 ✓");
});
