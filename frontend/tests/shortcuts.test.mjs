// Help overlay data: a closed list, help opens on "?", Esc closes.
import test from "node:test";
import assert from "node:assert/strict";
import { SHORTCUTS, isCloseKey, isHelpKey, shortcutCount } from "../src/lib/shortcuts.ts";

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
