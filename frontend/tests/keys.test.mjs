// Grid keyboard movement: clamped, wrapping only where Tab should wrap.
import test from "node:test";
import assert from "node:assert/strict";
import { moveFor, nextCell } from "../src/lib/keys.ts";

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
