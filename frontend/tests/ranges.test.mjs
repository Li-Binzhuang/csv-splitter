// Rectangle selection -> transaction ops. Pins the 1-based row / column-name
// grammar of crates/core/src/workbook/transaction.rs.
import test from "node:test";
import assert from "node:assert/strict";
import { cellsInRange, cellCount, boundsOf, rangeOps } from "../src/lib/ranges.ts";

test("bounds normalize a backwards drag", () => {
  assert.deepEqual(boundsOf({ row: 5, col: 2 }, { row: 2, col: 0 }), {
    top: 2,
    bottom: 5,
    left: 0,
    right: 2,
  });
  assert.equal(cellCount({ row: 5, col: 2 }, { row: 2, col: 0 }), 12);
});

test("cells are row-major and capped", () => {
  const cells = cellsInRange({ row: 0, col: 0 }, { row: 1, col: 1 });
  assert.deepEqual(cells, [
    { row: 0, col: 0 },
    { row: 0, col: 1 },
    { row: 1, col: 0 },
    { row: 1, col: 1 },
  ]);
  const capped = cellsInRange({ row: 0, col: 0 }, { row: 99, col: 9 }, 5);
  assert.equal(capped.length, 5, "cap stops the rectangle early");
});

test("ops use 1-based rows and header names", () => {
  const ops = rangeOps(
    [
      { row: 0, col: 0 },
      { row: 0, col: 2 },
    ],
    ["id", "city", "amount"],
    "0",
  );
  assert.equal(ops, "set:1:id:0;set:1:amount:0");
});

test("unknown columns are skipped, not emitted", () => {
  const ops = rangeOps(
    [
      { row: 0, col: 0 },
      { row: 0, col: 9 },
    ],
    ["id"],
    "x",
  );
  assert.equal(ops, "set:1:id:x", "the stale column never reaches the backend");
});


// The op grammar joins operations with `;`. A value with one would become two operations,
// and the reader would be told something was written that they never asked for.
test("a value the grammar cannot carry is refused, not spliced in", () => {
  const cells = [{ row: 0, col: 0 }, { row: 1, col: 0 }];
  assert.equal(rangeOps(cells, ["amount"], "a;b"), null);
  assert.equal(rangeOps(cells, ["amount"], "two\nlines"), null);
  // A colon is fine: it only ever appears inside the value segment.
  assert.equal(rangeOps(cells, ["amount"], "10:30"), "set:1:amount:10:30;set:2:amount:10:30");
  // Nothing writable is also null, so the caller has one branch to handle.
  assert.equal(rangeOps(cells, [""], "x"), null);
});
