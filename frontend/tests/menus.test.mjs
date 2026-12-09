// Menu model: seven sectioned menus, no typed commands, a cell context menu.
import test from "node:test";
import assert from "node:assert/strict";
import {
  CELL_MENU,
  MENUS,
  PANELS,
  QUICK_TOOLS,
  SECTION_LIMIT,
  itemsFor,
  largestSection,
  menuById,
  sectionsFor,
} from "../src/lib/menus.ts";

test("the menu bar has the seven product menus in order", () => {
  assert.deepEqual(
    MENUS.map((menu) => menu.id),
    ["file", "edit", "view", "data", "insert", "format", "help"],
  );
  assert.deepEqual(
    MENUS.map((menu) => menu.label),
    ["文件", "编辑", "视图", "数据", "插入", "格式", "帮助"],
  );
});

test("every entry is an action or a dialog, never a typed expression", () => {
  for (const menu of MENUS) {
    for (const item of menu.items) {
      assert.ok(["action", "dialog"].includes(item.kind), item.id);
      assert.ok(item.label.trim().length > 0, item.id);
      assert.ok(!/[=<>]/.test(item.label), `${item.id} label looks like an expression`);
    }
  }
  assert.deepEqual(itemsFor("nope"), []);
  assert.deepEqual(sectionsFor("nope"), []);
});

test("no dropdown section holds more than eight entries", () => {
  assert.ok(largestSection() <= SECTION_LIMIT, `largest section is ${largestSection()}`);
  for (const menu of MENUS) {
    for (const group of sectionsFor(menu.id)) {
      assert.ok(group.items.length <= SECTION_LIMIT, `${menu.id}/${group.section}`);
      assert.ok(group.section.length > 0, `${menu.id} has an unlabelled section`);
    }
  }
});

test("the same section stays together and keeps its order", () => {
  const groups = sectionsFor("data");
  assert.deepEqual(
    groups.map((group) => group.section),
    ["筛选与排序", "对比", "汇总与分析", "清洗与结构", "工作区", "质量", "分析视图", "报表与门禁"],
  );
  assert.equal(groups[0].items[0].id, "filter");
});

test("the quick bar is five tools and every panel is reachable from a menu", () => {
  assert.equal(QUICK_TOOLS.length, 5);
  assert.deepEqual(
    QUICK_TOOLS.map((tool) => tool.id),
    ["undo", "redo", "filter", "sort", "export"],
  );
  const ids = new Set(MENUS.flatMap((menu) => menu.items.map((item) => `panel:${item.id}`)));
  const panelIds = MENUS.flatMap((menu) =>
    menu.items.filter((item) => item.id.startsWith("panel:")).map((item) => item.id),
  );
  assert.equal(panelIds.length >= PANELS.length, true, "every panel has a menu entry");
  for (const panel of PANELS) assert.ok(panelIds.includes(`panel:${panel.id}`), panel.id);
  assert.equal(ids.size > 0, true);
});

test("the cell context menu covers the frequent cell actions", () => {
  const ids = CELL_MENU.map((item) => item.id);
  assert.ok(ids.includes("edit-cell") && ids.includes("filter-value"));
  assert.ok(ids.includes("sort-desc") && ids.includes("inspect-cell"));
  assert.ok(ids.includes("add-note"), "a note is one right-click away");
  assert.ok(ids.includes("insert-row-above") && ids.includes("delete-row"));
});

test("a dialog label that already ends in … is not decorated twice", async () => {
  const { MENUS } = await import("../src/lib/menus.ts");
  const body = await import("node:fs").then((fs) =>
    fs.readFileSync(new URL("../src/components/MenuBar.tsx", import.meta.url), "utf8"),
  );
  // The renderer decides; this asserts the guard exists, since a duplicate reads as a typo.
  assert.match(body, /label\.endsWith\("…"\)/);
  assert.ok(MENUS.flatMap((menu) => menu.items).some((item) => item.label.endsWith("…")));
});

// A dialog whose title is the same words in a different order reads like a different
// feature (格式转换… opened a panel titled 转换格式). Titles must not be anagrams of their
// menu label.
test("no dialog title is just its menu label rearranged", async () => {
  const { readdirSync, readFileSync } = await import("node:fs");
  const { join } = await import("node:path");
  const menus = readFileSync(new URL("../src/lib/menus.ts", import.meta.url), "utf8");
  const labels = [...menus.matchAll(/\{ id: "[^"]+", label: "([^"]+)", kind: "dialog"/g)].map(
    (match) => match[1].replace("…", "").replace(/\s/g, ""),
  );
  const dir = new URL("../src/components/", import.meta.url).pathname;
  const titles = [];
  for (const entry of readdirSync(dir)) {
    if (!entry.endsWith(".tsx")) continue;
    const body = readFileSync(join(dir, entry), "utf8");
    for (const match of body.matchAll(/<h2[^>]*>([^<{]+)<\/h2>/g)) {
      titles.push({ title: match[1].trim().replace(/\s/g, ""), file: entry });
    }
  }
  const anagrams = [];
  for (const label of labels) {
    for (const { title, file } of titles) {
      if (title !== label && [...title].sort().join("") === [...label].sort().join("")) {
        anagrams.push(`${label} ←→ ${title} (${file})`);
      }
    }
  }
  assert.deepEqual(anagrams, []);
});

// A menu item that sends a command id nobody handles looks available and does nothing —
// exactly what 插入 → 备注… did before it was wired. Top-level menus, panels and the cell
// context menu are dispatched elsewhere, so they are excluded; everything else must have a
// handler in the table's command map or the app's runCommand.
test("every menu command has somebody to handle it", async () => {
  const { readFileSync } = await import("node:fs");
  const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
  const menuSrc = read("../src/lib/menus.ts");
  const table = read("../src/components/DataTable.tsx");
  const app = read("../src/App.tsx");

  const topLevel = new Set([...menuSrc.matchAll(/^ {4}id: "([a-z0-9-]+)",\n {4}label:/gm)].map((m) => m[1]));
  const panels = new Set([...menuSrc.matchAll(/\{ id: "([a-z0-9-]+)", label: "[^"]*" \}/g)].map((m) => m[1]));
  const cell = new Set(
    [...menuSrc.slice(menuSrc.indexOf("export const CELL_MENU")).matchAll(/\{ id: "([a-z0-9-]+)"/g)].map((m) => m[1]),
  );

  const block = table.slice(table.indexOf("commands.current = {"), table.indexOf("\n    };", table.indexOf("commands.current = {")));
  const handlers = new Set([
    ...[...block.matchAll(/^ {6}"?([a-z0-9-]+)"?: \(/gm)].map((m) => m[1]),
    ...[...table.matchAll(/id === "([a-z0-9-]+)"/g)].map((m) => m[1]),
    ...[...app.matchAll(/id === "([a-z0-9-]+)"/g)].map((m) => m[1]),
  ]);
  // The quick bar has its own dispatcher (undo/redo/filter/sort, and an 导出 dropdown).
  const quick = new Set(
    [...menuSrc.slice(menuSrc.indexOf("export const QUICK_TOOLS"), menuSrc.indexOf("export interface PanelEntry"))
      .matchAll(/\{ id: "([a-z0-9-]+)"/g)].map((m) => m[1]),
  );

  const ids = [...menuSrc.matchAll(/id: "([a-z0-9-]+)"/g)].map((m) => m[1]);
  const unhandled = [...new Set(ids)].filter(
    (id) => !topLevel.has(id) && !panels.has(id) && !cell.has(id) && !quick.has(id) && !handlers.has(id),
  );
  assert.deepEqual(unhandled, []);
});
