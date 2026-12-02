// Narrow screens float the drawer instead of squeezing the table.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DRAWER_OVERLAY_BREAKPOINT, drawerOverlays, overlayDrawerWidth } from "../src/lib/drawerlayout.ts";

test("the breakpoint is a real width, not a guess", () => {
  assert.equal(DRAWER_OVERLAY_BREAKPOINT, 1000);
  assert.equal(drawerOverlays(1280), false);
  assert.equal(drawerOverlays(999), true);
  assert.equal(drawerOverlays(0), false);
  assert.equal(drawerOverlays(Number.NaN), false);
});

test("an overlaid drawer leaves part of the table visible", () => {
  assert.ok(overlayDrawerWidth(683) <= 420);
  assert.ok(overlayDrawerWidth(683) < 683, "不能占满整个窗口");
  assert.ok(overlayDrawerWidth(400) >= 240, "再窄也要能读");
});

test("the stylesheet applies the same breakpoint as the helper", () => {
  const css = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
  assert.match(css, /@media \(max-width: 999px\)/, "断点必须与抽屉常量一致（1000 以下）");
  assert.match(css, /\.side-drawer\s*{[^}]*position:\s*fixed/s, "窄屏抽屉应浮在表格上");
  // 420 must mean 420: padding outside the cap would make it wider than promised.
  assert.match(css, /@media \(max-width: 999px\)[\s\S]*\.side-drawer\s*{[^}]*box-sizing:\s*border-box/);
});
