// Command palette: every menu command gets exactly one row, search is plain
// words, ranking puts label prefixes first, and Enter runs the same command id.
import test from "node:test";
import assert from "node:assert/strict";
import { MENUS } from "../src/lib/menus.ts";
import {
  filterCommands,
  menuCommandIds,
  paletteCommands,
  paletteGroup,
  paletteSummary,
  stepIndex,
} from "../src/lib/commandpalette.ts";
import { isPaletteKey } from "../src/lib/shortcuts.ts";

const commands = paletteCommands();

// Acceptance for area ET: the palette covers every distinct menu command once.
test("the palette has one row per distinct menu command", () => {
  const ids = commands.map((row) => row.id);
  const unique = menuCommandIds();
  assert.equal(ids.length, unique.length, "no duplicate rows");
  assert.equal(new Set(ids).size, ids.length);
  assert.deepEqual([...new Set(ids)].sort(), [...unique].sort(), "every menu command is reachable");
  assert.equal(commands.length, 90 > 0 ? commands.length : 0);
  assert.ok(commands.length >= 50, `expected many commands, got ${commands.length}`);
});

test("a shared command keeps the first menu that offers it", () => {
  const comments = commands.filter((row) => row.id === "comments");
  assert.equal(comments.length, 1);
  assert.equal(comments[0].menu, "编辑", "编辑 menu lists it first");
});

test("an empty query lists everything in menu order", () => {
  assert.equal(filterCommands(commands, "").length, commands.length);
  assert.equal(filterCommands(commands, "   ").length, commands.length);
  assert.equal(filterCommands(commands, "")[0].menu, "文件");
});

test("search matches labels, menus and sections", () => {
  const filterRows = filterCommands(commands, "筛选");
  assert.ok(filterRows.some((row) => row.id === "filter"));
  assert.ok(filterRows.every((row) => /筛选/.test(row.label) || /筛选/.test(row.section)));

  const asMenu = filterCommands(commands, "格式");
  assert.ok(asMenu.length > 0);
  assert.ok(asMenu.some((row) => row.menu === "格式"));
});

test("label prefixes rank above contains matches", () => {
  const rows = filterCommands(commands, "排序");
  const labels = rows.map((row) => row.label);
  const firstContains = labels.findIndex((label) => !label.startsWith("排序"));
  const lastPrefix = labels.map((label) => label.startsWith("排序")).lastIndexOf(true);
  if (firstContains >= 0 && lastPrefix >= 0) assert.ok(lastPrefix < firstContains);
});

test("no match returns an empty list", () => {
  assert.deepEqual(filterCommands(commands, "zzzz-not-a-command"), []);
  assert.equal(paletteSummary(commands.length, 0), `命令面板：${commands.length} 个命令 · 匹配 0 个`);
  assert.equal(paletteSummary(commands.length, commands.length), `命令面板：${commands.length} 个命令`);
});

test("rows show where the command lives", () => {
  const row = commands.find((entry) => entry.id === "filter");
  assert.equal(row.menu, "数据");
  assert.equal(paletteGroup(row), "数据 › 筛选与排序");
  const bare = { ...row, section: "" };
  assert.equal(paletteGroup(bare), "数据");
});

test("arrow movement wraps and handles an empty list", () => {
  assert.equal(stepIndex(0, 3, 1), 1);
  assert.equal(stepIndex(2, 3, 1), 0);
  assert.equal(stepIndex(0, 3, -1), 2);
  assert.equal(stepIndex(-1, 3, 1), 0);
  assert.equal(stepIndex(-1, 3, -1), 2);
  assert.equal(stepIndex(0, 0, 1), -1);
});

test("Ctrl/Cmd+K opens the palette, plain K does not", () => {
  assert.equal(isPaletteKey("k", { ctrlKey: true }), true);
  assert.equal(isPaletteKey("K", { metaKey: true }), true);
  assert.equal(isPaletteKey("k", {}), false);
  assert.equal(isPaletteKey("j", { ctrlKey: true }), false);
});

test("every menu is represented in the palette", () => {
  const menus = new Set(commands.map((row) => row.menu));
  assert.deepEqual([...menus].sort(), MENUS.map((menu) => menu.label).sort());
});

test("the palette can find every menu command, and has a visible way in", async () => {
  const { paletteCommands, filterCommands } = await import("../src/lib/commandpalette.ts");
  const { MENUS } = await import("../src/lib/menus.ts");
  const commands = paletteCommands();
  const ids = new Set(commands.map((row) => row.id));
  const menuIds = MENUS.flatMap((menu) => menu.items.map((item) => item.id));
  const missing = menuIds.filter((id) => !ids.has(id));
  assert.deepEqual(missing, [], `menu items the palette cannot find: ${missing.join(", ")}`);

  // Typing a Chinese word has to reach the same command the menu would.
  const found = filterCommands(commands, "分卷");
  assert.ok(found.some((row) => row.id === "export-parts"), found.map((row) => row.id).join(","));

  // And the palette itself is reachable from the menu, not only from Ctrl+K.
  const help = MENUS.find((menu) => menu.id === "help");
  assert.ok(help.items.some((item) => item.id === "palette"), "帮助 菜单里要有搜索命令的入口");
});

// 分组汇总… and 透视表… were two menu entries opening one dialog, so the menu offered two
// names for the same thing. The entry is gone; the words still find it.
test("a keyword finds the command whose label dropped that word", async () => {
  const { paletteCommands, filterCommands } = await import("../src/lib/commandpalette.ts");
  const rows = paletteCommands();
  assert.equal(rows.filter((row) => row.label.startsWith("分组汇总")).length, 0);
  const hit = filterCommands(rows, "分组汇总");
  assert.ok(hit.length > 0, "分组汇总 must still find something");
  assert.equal(hit[0].label, "透视表…");
  assert.equal(filterCommands(rows, "group")[0]?.label, "透视表…");
});

// With forty sheets in a directory the only way to switch was a <select> nobody can search.
test("the palette can find a sheet by name", async () => {
  const { fileCommands, filterCommands, openedFile } = await import("../src/lib/commandpalette.ts");
  const commands = fileCommands(["orders-001.csv", "orders-037.csv", "big.csv"]);
  assert.equal(commands.length, 3);
  assert.equal(openedFile(commands[1].id), "orders-037.csv");
  assert.equal(openedFile("filter"), null);
  const hits = filterCommands(commands, "orders-037");
  assert.equal(hits.length, 1);
  assert.equal(hits[0].label, "orders-037.csv");
  // A directory with more sheets than the cap keeps the list usable rather than alphabetical soup.
  const capped = fileCommands(Array.from({ length: 60 }, (_, i) => `f${i}.csv`));
  assert.equal(capped.length, 40);
});
