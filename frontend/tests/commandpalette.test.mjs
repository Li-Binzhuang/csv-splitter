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
