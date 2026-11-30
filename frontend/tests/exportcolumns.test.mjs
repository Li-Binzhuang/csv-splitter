// Export columns: order, toggling, parameter and label.
import test from "node:test";
import assert from "node:assert/strict";
import { columnsParam, normalizePick, pickAll, pickLabel, togglePick } from "../src/lib/exportcolumns.ts";

const columns = ["id", "city", "amount"];

test("the pick follows the sheet's order, not the click order", () => {
  assert.deepEqual(normalizePick(columns, ["amount", "id"]), ["id", "amount"]);
  assert.deepEqual(togglePick(columns, ["amount"], "id"), ["id", "amount"]);
  assert.deepEqual(togglePick(columns, ["id"], "id"), []);
});

test("an empty or full pick means the plain link (no columns parameter)", () => {
  assert.equal(columnsParam(columns, pickAll(columns).columns), undefined);
  assert.equal(columnsParam(columns, []), undefined);
  assert.equal(columnsParam(columns, ["id", "city"]), "id,city");
});

test("the label counts the selection", () => {
  assert.equal(pickLabel(columns, pickAll(columns).columns), "全部 3 列");
  assert.equal(pickLabel(columns, ["id"]), "仅导出 1 / 3 列");
  assert.equal(pickLabel(columns, []), "未选择列");
});
