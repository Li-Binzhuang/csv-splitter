// The drawer remembers how wide you made it, and cannot be dragged into absurdity.
import test from "node:test";
import assert from "node:assert/strict";
import {
  DRAWER_DEFAULT,
  DRAWER_MAX,
  DRAWER_MIN,
  clampDrawerWidth,
  resizeFromDrag,
} from "../src/lib/drawerwidth.ts";

test("widths outside the range are pulled back in", () => {
  assert.equal(clampDrawerWidth(100), DRAWER_MIN);
  assert.equal(clampDrawerWidth(5000), DRAWER_MAX);
  assert.equal(clampDrawerWidth(420), 420);
  assert.equal(clampDrawerWidth(Number.NaN), DRAWER_DEFAULT);
});

test("dragging left widens, dragging right narrows", () => {
  assert.equal(resizeFromDrag(400, -100), 500);
  assert.equal(resizeFromDrag(400, 100), 300);
  // A big drag still lands inside the range.
  assert.equal(resizeFromDrag(400, 5000), DRAWER_MIN);
  assert.equal(resizeFromDrag(400, -5000), DRAWER_MAX);
});

test("the default is inside the range", () => {
  assert.ok(DRAWER_DEFAULT >= DRAWER_MIN && DRAWER_DEFAULT <= DRAWER_MAX);
});
