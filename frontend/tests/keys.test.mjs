// Grid keyboard movement: clamped, wrapping only where Tab should wrap.
import test from "node:test";
import assert from "node:assert/strict";
import { moveFor, nextCell, tabExitsGrid } from "../src/lib/keys.ts";

test("maps keys to moves, Shift+Tab reverses", () => {
  assert.equal(moveFor("ArrowUp"), "up");
  assert.equal(moveFor("ArrowDown"), "down");
  assert.equal(moveFor("Tab"), "tab");
  assert.equal(moveFor("Tab", true), "backtab");
  assert.equal(moveFor("Escape"), null);
  assert.equal(moveFor("Home"), "home");
});

test("arrows clamp at the edges", () => {
  assert.deepEqual(nextCell({ row: 0, col: 0 }, "up", 10, 3), { row: 0, col: 0 });
  assert.deepEqual(nextCell({ row: 0, col: 0 }, "left", 10, 3), { row: 0, col: 0 });
  assert.deepEqual(nextCell({ row: 9, col: 2 }, "down", 10, 3), { row: 9, col: 2 });
  assert.deepEqual(nextCell({ row: 9, col: 2 }, "right", 10, 3), { row: 9, col: 2 });
});

test("Tab wraps to the next row, Shift+Tab to the previous", () => {
  assert.deepEqual(nextCell({ row: 0, col: 2 }, "tab", 10, 3), { row: 1, col: 0 });
  assert.deepEqual(nextCell({ row: 5, col: 0 }, "backtab", 10, 3), { row: 4, col: 2 });
  assert.deepEqual(nextCell({ row: 9, col: 2 }, "tab", 10, 3), { row: 9, col: 2 });
});

test("Home/End jump within the row", () => {
  assert.deepEqual(nextCell({ row: 3, col: 1 }, "home", 10, 3), { row: 3, col: 0 });
  assert.deepEqual(nextCell({ row: 3, col: 1 }, "end", 10, 3), { row: 3, col: 2 });
});

test("an empty sheet never produces an out-of-bounds cell", () => {
  assert.deepEqual(nextCell({ row: 0, col: 0 }, "tab", 0, 0), { row: 0, col: 0 });
});

test("Ctrl+Home / Ctrl+End jump to the ends of the sheet", () => {
  assert.equal(moveFor("Home", false, true), "first");
  assert.equal(moveFor("End", false, true), "last");
  assert.deepEqual(nextCell({ row: 500, col: 2 }, "first", 1000, 3), { row: 0, col: 2 });
  assert.deepEqual(nextCell({ row: 5, col: 1 }, "last", 1000, 3), { row: 999, col: 1 });
});

test("PageUp/PageDown move one page of rows and clamp", () => {
  assert.equal(moveFor("PageDown"), "pagedown");
  assert.equal(moveFor("PageUp"), "pageup");
  assert.deepEqual(nextCell({ row: 10, col: 0 }, "pagedown", 1000, 3, 25), { row: 35, col: 0 });
  assert.deepEqual(nextCell({ row: 10, col: 0 }, "pageup", 1000, 3, 25), { row: 0, col: 0 });
  assert.deepEqual(nextCell({ row: 990, col: 0 }, "pagedown", 1000, 3, 25), { row: 999, col: 0 });
  // A zero-height viewport still moves at least one row, never stays put forever.
  assert.deepEqual(nextCell({ row: 3, col: 0 }, "pagedown", 1000, 3, 0), { row: 4, col: 0 });
});

test("the grid takes keys itself, but never steals them from a field", async () => {
  const { startsSelection, ownsKeys } = await import("../src/lib/keys.ts");
  assert.equal(startsSelection("ArrowDown"), true);
  assert.equal(startsSelection("PageDown"), true);
  assert.equal(startsSelection("Enter"), false);
  assert.equal(ownsKeys({ tagName: "INPUT" }), true);
  assert.equal(ownsKeys({ tagName: "div", isContentEditable: true }), true);
  assert.equal(ownsKeys({ tagName: "DIV" }), false);
  assert.equal(ownsKeys(null), false);
});

test("only Enter and F2 open the editor", async () => {
  const { opensEditor } = await import("../src/lib/keys.ts");
  assert.equal(opensEditor("Enter"), true);
  assert.equal(opensEditor("F2"), true);
  assert.equal(opensEditor("ArrowDown"), false);
  assert.equal(opensEditor("a"), false);
});

test("a column is scrolled into view with the smallest move", async () => {
  const { nextScrollLeft } = await import("../src/lib/keys.ts");
  // already visible: nothing moves
  assert.equal(nextScrollLeft(100, 500, 200, 80), 100);
  // to the right of the viewport
  assert.equal(nextScrollLeft(0, 500, 560, 80), 140);
  // to the left of it
  assert.equal(nextScrollLeft(300, 500, 120, 80), 120);
  // never negative, and a zero viewport is a no-op
  assert.equal(nextScrollLeft(0, 500, -20, 80), 0);
  assert.equal(nextScrollLeft(42, 0, 900, 80), 42);
});

test("Tab leaves the sheet when it cannot move the cursor", () => {
  // The edge cases, which are the whole point: swallowing Tab there traps the keyboard.
  const last = { row: 9, col: 2 };
  const first = { row: 0, col: 0 };
  assert.equal(tabExitsGrid("tab", last, nextCell(last, "tab", 10, 3)), true);
  assert.equal(tabExitsGrid("backtab", first, nextCell(first, "backtab", 10, 3)), true);
  // Inside the sheet Tab still moves the cursor, so it must not escape.
  const middle = { row: 4, col: 1 };
  assert.equal(tabExitsGrid("tab", middle, nextCell(middle, "tab", 10, 3)), false);
  assert.equal(tabExitsGrid("backtab", middle, nextCell(middle, "backtab", 10, 3)), false);
  // Arrows never escape, even at the edges.
  assert.equal(tabExitsGrid("down", last, nextCell(last, "down", 10, 3)), false);
  assert.equal(tabExitsGrid("left", first, nextCell(first, "left", 10, 3)), false);
});
