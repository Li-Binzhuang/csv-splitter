// Which element carries the keyboard focus ring (area GV).
//
// The sheet is one focusable scroll box, so the browser's own outline would sit on the
// box while the cursor sits on a cell. These tests hold the rule that decides the one
// indicator, and that the ring's DOM id always names the cursor cell.
import test from "node:test";
import assert from "node:assert/strict";
import {
  activeCellId,
  cellDomId,
  cellRendered,
  firstVisibleRow,
  focusIndicator,
} from "../src/lib/gridfocus.ts";

const base = {
  focused: true,
  editing: false,
  selection: { row: 3, col: 2 },
  rendered: { from: 0, to: 50 },
  columns: 6,
};

test("the ring names exactly the cursor cell", () => {
  const indicator = focusIndicator(base);
  assert.equal(indicator, "cell");
  assert.equal(activeCellId(base), cellDomId(base.selection.row, base.selection.col));
  assert.equal(activeCellId(base), "cell-r3-c2");
});

test("an unfocused sheet draws no focus ring", () => {
  const state = { ...base, focused: false };
  assert.equal(focusIndicator(state), "none");
  assert.equal(activeCellId(state), null);
});

test("a focused sheet with no cursor rings the box instead", () => {
  const state = { ...base, selection: null };
  assert.equal(focusIndicator(state), "wrap");
  assert.equal(activeCellId(state), null);
});

test("an open editor owns the focus, so no ring is drawn", () => {
  const state = { ...base, editing: true };
  assert.equal(focusIndicator(state), "none");
  assert.equal(activeCellId(state), null);
});

test("a cursor outside the painted window cannot own the ring", () => {
  const below = { ...base, selection: { row: 900, col: 0 } };
  const above = { ...base, selection: { row: -1, col: 0 } };
  assert.equal(cellRendered(below), false);
  assert.equal(cellRendered(above), false);
  assert.equal(focusIndicator(below), "wrap");
  assert.equal(activeCellId(above), null);
});

test("the window edges are inclusive at the top and exclusive at the bottom", () => {
  assert.equal(cellRendered({ ...base, selection: { row: 0, col: 0 } }), true);
  assert.equal(cellRendered({ ...base, selection: { row: 50, col: 0 } }), false);
});

test("a column the sheet no longer has cannot own the ring", () => {
  const state = { ...base, selection: { row: 1, col: 6 }, columns: 6 };
  assert.equal(cellRendered(state), false);
  assert.equal(focusIndicator(state), "wrap");
});

test("two sheets on one page never share a cell id", () => {
  const state = { ...base, scope: "compare" };
  assert.equal(activeCellId(state), "compare-r3-c2");
  assert.notEqual(activeCellId(state), activeCellId(base));
});

test("cell ids are stable and never collide across rows and columns", () => {
  assert.equal(cellDomId(1, 2), cellDomId(1, 2));
  const ids = new Set([
    cellDomId(1, 23),
    cellDomId(12, 3),
    cellDomId(1, 2),
    cellDomId(11, 23),
  ]);
  assert.equal(ids.size, 4);
});

test("the cursor starts on the row the user is looking at", () => {
  // Scrolled to row 164 (measured row height 24.5): starting at row 0 would put the
  // ring on a cell nobody can see.
  assert.equal(firstVisibleRow(164 * 25, 25, 200), 164);
  assert.equal(firstVisibleRow(0, 25, 200), 0);
  // Clamped both ways: past the end and a broken row height must not escape the sheet.
  assert.equal(firstVisibleRow(999 * 25, 25, 200), 199);
  assert.equal(firstVisibleRow(-40, 25, 200), 0);
  assert.equal(firstVisibleRow(100, 0, 200), 100);
  assert.equal(firstVisibleRow(100, Number.NaN, 200), 100);
  assert.equal(firstVisibleRow(100, 25, 0), 0);
});
