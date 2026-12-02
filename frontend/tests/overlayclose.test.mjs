// The floating drawer must be escapable, and must not steal Escape from its own dialogs.
import test from "node:test";
import assert from "node:assert/strict";
import { escapeClosesDrawer, showsScrim } from "../src/lib/overlayclose.ts";

test("Escape closes the drawer only when it is actually floating", () => {
  assert.equal(escapeClosesDrawer({ overlay: true, dialogOpen: false }), true);
  assert.equal(escapeClosesDrawer({ overlay: false, dialogOpen: false }), false);
});

test("a dialog on top keeps Escape for itself", () => {
  assert.equal(escapeClosesDrawer({ overlay: true, dialogOpen: true }), false);
});

test("the dimmed layer exists only over an open floating drawer", () => {
  assert.equal(showsScrim(true, true), true);
  assert.equal(showsScrim(true, false), false);
  assert.equal(showsScrim(false, true), false);
});
