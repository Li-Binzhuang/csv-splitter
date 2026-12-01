// Search shortcut detection.
import test from "node:test";
import assert from "node:assert/strict";
import { isSearchShortcut, searchShortcutHint } from "../src/lib/favshortcut.ts";

test("ctrl or cmd F focuses search", () => {
  assert.equal(isSearchShortcut("f", true, false), true);
  assert.equal(isSearchShortcut("F", false, true), true);
  assert.equal(isSearchShortcut("f", false, false), false);
  assert.match(searchShortcutHint(), /Ctrl\+F/);
});
