// Reaching a menu item from either menu-bar state.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { menuOpenStep } from "../scripts/lib/menuopen.mjs";

test("nothing open: click the menu, no Escape needed", () => {
  assert.deepEqual(menuOpenStep(null, "文件"), { pressEscape: false, clickMenu: true });
});

test("the target is already open: use it as it is, no click that would shut it", () => {
  assert.deepEqual(menuOpenStep("文件", "文件"), { pressEscape: false, clickMenu: false });
});

test("a different menu is open: Escape it first, then click the target", () => {
  assert.deepEqual(menuOpenStep("编辑", "文件"), { pressEscape: true, clickMenu: true });
});

test("the end-to-end script asks the plan instead of always Escape-and-click", () => {
  const source = readFileSync(new URL("../scripts/check_exportcap_e2e.mjs", import.meta.url), "utf8");
  assert.match(source, /import \{ menuOpenStep \} from "\.\/lib\/menuopen\.mjs";/);
  assert.match(source, /const step = menuOpenStep\(await openMenuLabel\(\), menuLabel\);/);
  // The state has to come from the DOM, not from a guess: aria-expanded is what
  // MenuBar.tsx sets on the button whose dropdown is showing.
  assert.match(source, /getAttribute\('aria-expanded'\) === 'true'/);
  // Both branches are guarded by the plan, so neither runs unconditionally.
  assert.match(source, /if \(step\.pressEscape\)/);
  assert.match(source, /if \(step\.clickMenu\)/);
});
