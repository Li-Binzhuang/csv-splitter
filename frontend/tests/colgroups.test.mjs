// Column groups: parse/save, per-sheet filtering, hide/restore, summary.
import test from "node:test";
import assert from "node:assert/strict";
import {
  COL_GROUPS_V1,
  groupHidden,
  groupSummary,
  groupsFor,
  parseGroups,
  removeGroup,
  saveGroup,
} from "../src/lib/colgroups.ts";

const group = { name: "地址组", path: "orders.csv", columns: ["city", "note"], collapsed: false };

test("groups round-trip and only touch their own columns", () => {
  const map = saveGroup(parseGroups(null), group);
  const back = parseGroups(JSON.stringify(map));
  assert.deepEqual(groupsFor(back, "orders.csv").map((g) => g.name), ["地址组"]);
  assert.equal(groupsFor(back, "big.csv").length, 0);
  assert.deepEqual(groupHidden(["id"], group, true), ["id", "city", "note"]);
  assert.deepEqual(groupHidden(["id", "city", "note", "amount"], group, false), ["id", "amount"]);
  assert.equal(removeGroup(back, "地址组")["地址组"], undefined);
  assert.equal(COL_GROUPS_V1, "csvx.colgroups.v1");
  assert.equal(groupSummary({ ...group, collapsed: true }), "2 列 · 已折叠");
});
