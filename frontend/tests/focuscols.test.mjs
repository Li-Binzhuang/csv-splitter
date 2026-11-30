// Focus-column shortcut: hide the others and restore them.
import test from "node:test";
import assert from "node:assert/strict";
import { focusColumn, focusLabel, hiddenByFocus, restoreLabel } from "../src/lib/focuscols.ts";

const columns = ["id", "city", "amount"];

test("focus keeps exactly the chosen column visible", () => {
  assert.deepEqual(focusColumn(columns, "city"), ["id", "amount"]);
  assert.deepEqual(hiddenByFocus(columns, ["city"]), ["id", "amount"]);
  assert.deepEqual(focusColumn(columns, "missing"), []);
});

test("labels count the hidden columns in human terms", () => {
  assert.equal(focusLabel(columns, "city"), "只看 city（隐藏其他 2 列）");
  assert.equal(focusLabel(["id"], "id"), "只看 id");
  assert.equal(restoreLabel([]), "显示全部列");
  assert.equal(restoreLabel(["id", "city"]), "显示全部列（恢复 2 个列）".replace("个列", "列"));
});
