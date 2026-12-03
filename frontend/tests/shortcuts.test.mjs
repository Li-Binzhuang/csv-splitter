// Help overlay data: a closed list, help opens on "?", Esc closes.
import test from "node:test";
import assert from "node:assert/strict";
import {
  SHORTCUTS,
  filterShortcuts,
  shortcutSearchLabel,
  isCloseKey,
  isHelpKey,
  resolveShortcut,
  shortcutCount,
} from "../src/lib/shortcuts.ts";

test("every shortcut names both keys and an action", () => {
  for (const shortcut of SHORTCUTS) {
    assert.ok(shortcut.keys.trim().length > 0);
    assert.ok(shortcut.action.trim().length > 0);
  }
  assert.equal(shortcutCount(), SHORTCUTS.length);
});

test("help opens on ? and closes on Escape", () => {
  assert.equal(isHelpKey("?"), true);
  assert.equal(isHelpKey("Shift"), false);
  assert.equal(isCloseKey("Escape"), true);
  assert.equal(isCloseKey("?"), false);
});

test("new actions resolve only with Ctrl/Cmd + Shift", () => {
  assert.equal(resolveShortcut("f", { ctrlKey: true, shiftKey: true }), "find-all");
  assert.equal(resolveShortcut("V", { metaKey: true, shiftKey: true }), "paste");
  assert.equal(resolveShortcut("r", { ctrlKey: true, shiftKey: true }), "freeze-rows");
  assert.equal(resolveShortcut("c", { ctrlKey: true, shiftKey: true }), "focus-column");
  assert.equal(resolveShortcut("f", { ctrlKey: true }), null, "plain Ctrl+F is browser find");
  assert.equal(resolveShortcut("v", { ctrlKey: true, shiftKey: true, altKey: true }), null);
  assert.equal(resolveShortcut("x", { ctrlKey: true, shiftKey: true }), null);
});

test("the help sheet advertises the new bindings", () => {
  assert.ok(SHORTCUTS.some((item) => item.keys.includes("Ctrl+Shift+F")));
  assert.ok(SHORTCUTS.some((item) => item.keys.includes("Ctrl+Shift+V")));
});

test("shortcut help is searchable", () => {
  assert.equal(filterShortcuts("").length, SHORTCUTS.length);
  assert.equal(filterShortcuts("粘贴").length >= 1, true);
  assert.equal(filterShortcuts("Ctrl+Shift+V").length, 1);
  assert.equal(filterShortcuts("zzz").length, 0);
  assert.equal(shortcutSearchLabel(2, SHORTCUTS.length), `2 / ${SHORTCUTS.length} 条快捷键`);
  assert.ok(shortcutCount() > 0);
});

test("the help text matches what the grid actually does", async () => {
  const { SHORTCUTS } = await import("../src/lib/shortcuts.ts");
  const byKey = new Map(SHORTCUTS.map((entry) => [entry.keys, entry.action]));
  // Measured in the browser: a single click selects, a double click edits.
  assert.match(byKey.get("点击"), /双击/);
  assert.ok(byKey.has("双击"), "double-click deserves its own line");
  // Enter opens the editor when the cell is selected.
  assert.match(byKey.get("Enter"), /开始编辑/);
  // Esc cancels without writing, and says so.
  assert.match(byKey.get("Esc"), /不写入/);
});

// The grid implements Shift+wheel (src/lib/wheel.ts); the help overlay is the only place a
// user can find that out, so the entry has to stay.
test("the help list mentions Shift+wheel", () => {
  assert.ok(SHORTCUTS.some((item) => item.keys.includes("Shift+滚轮")));
});
