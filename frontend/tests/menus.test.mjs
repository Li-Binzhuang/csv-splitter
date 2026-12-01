// Menu model: five groups, no typed commands, a cell context menu.
import test from "node:test";
import assert from "node:assert/strict";
import { CELL_MENU, MENUS, itemsFor, menuById } from "../src/lib/menus.ts";

test("the toolbar has the five product menus", () => {
  assert.deepEqual(MENUS.map((menu) => menu.id), ["file", "edit", "view", "data", "format"]);
  assert.deepEqual(MENUS.map((menu) => menu.label), ["文件", "编辑", "视图", "数据", "格式"]);
});

test("every entry is an action or a dialog, never a typed expression", () => {
  for (const menu of MENUS) {
    for (const item of menu.items) {
      assert.ok(["action", "dialog"].includes(item.kind), item.id);
      assert.ok(item.label.trim().length > 0, item.id);
    }
  }
  assert.deepEqual(itemsFor("nope"), []);
  assert.equal(menuById("view")?.items.length, 13);
});

test("the cell context menu covers the frequent cell actions", () => {
  const ids = CELL_MENU.map((item) => item.id);
  assert.ok(ids.includes("edit-cell") && ids.includes("filter-value"));
  assert.ok(ids.includes("sort-desc") && ids.includes("inspect-cell"));
  assert.ok(ids.includes("add-note"), "a note is one right-click away");
  assert.ok(ids.includes("insert-row-above") && ids.includes("delete-row"));
});
