// Freeze panes: the plan the dialog promises is exactly the rows and columns the
// grid freezes, and the summary reads in words.
import test from "node:test";
import assert from "node:assert/strict";
import {
  MAX_FREEZE_COLS,
  clampFreezeRows,
  freezeColOptions,
  freezePanePlan,
  freezeRowOptions,
  frozenCounts,
  paneCellFrozen,
  paneSummary,
} from "../src/lib/frozenpane.ts";

const visible = ["id", "cust_no", "city", "amount", "note", "ts"];

// Acceptance for area FB: frozen rows × frozen columns === what was chosen.
test("the plan freezes exactly the chosen rows and leading columns", () => {
  const plan = freezePanePlan(2, 3, visible);
  assert.equal(plan.rows, 2);
  assert.deepEqual(plan.columns, ["id", "cust_no", "city"]);
  assert.equal(plan.rows * plan.columns.length, 6, "2 rows × 3 columns");
  assert.deepEqual(freezePanePlan(0, 0, visible), { rows: 0, columns: [] });
  assert.deepEqual(freezePanePlan(3, 6, visible).columns.length, MAX_FREEZE_COLS, "capped at 5 columns");
  assert.equal(freezePanePlan(1, 99, visible).columns.length, MAX_FREEZE_COLS, "never more than the cap");
});

test("row counts snap to the offered options", () => {
  assert.deepEqual(freezeRowOptions(), [0, 1, 2, 3, 5]);
  assert.equal(clampFreezeRows(4), 3);
  assert.equal(clampFreezeRows(99), 5);
  assert.equal(clampFreezeRows(-2), 0);
  assert.equal(clampFreezeRows(Number.NaN), 0);
  assert.equal(clampFreezeRows(2.6), 3, "rounded to the nearest offered option");
});

test("column options depend on how many columns the sheet shows", () => {
  assert.deepEqual(freezeColOptions(visible), [0, 1, 2, 3, 4, 5]);
  assert.deepEqual(freezeColOptions(["a", "b"]), [0, 1, 2]);
  assert.deepEqual(freezeColOptions([]), [0]);
});

test("the summary names both counts", () => {
  assert.equal(paneSummary(0, 0), "未冻结");
  assert.equal(paneSummary(2, 3), "冻结 2 行 × 3 列");
  assert.equal(paneSummary(2, 0), "只冻结 2 行");
  assert.equal(paneSummary(0, 3), "只冻结 3 列");
});

test("the preview shades exactly the frozen corner", () => {
  const frozen = [];
  for (let row = 0; row < 4; row += 1) {
    for (let col = 0; col < 5; col += 1) {
      if (paneCellFrozen(row, col, 2, 3)) frozen.push([row, col]);
    }
  }
  // 4×5 minus the 2×2 scrolling area = 20 − 4 = 16 shaded cells.
  assert.equal(frozen.length, 16);
  assert.equal(paneCellFrozen(1, 4, 2, 3), true, "frozen rows shade the whole width");
  assert.equal(paneCellFrozen(3, 2, 2, 3), true, "frozen columns shade every row");
  assert.equal(paneCellFrozen(2, 3, 2, 3), false, "the scrolling corner stays clear");
});

test("reading back what is frozen matches the stored state", () => {
  assert.deepEqual(frozenCounts(2, ["id", "cust_no", "city"], visible), { rows: 2, cols: 3 });
  assert.deepEqual(frozenCounts(0, [], visible), { rows: 0, cols: 0 });
  assert.deepEqual(frozenCounts(9, ["id"], visible), { rows: 5, cols: 1 }, "row cap applied on read");
  assert.deepEqual(
    frozenCounts(2, ["id", "gone", "city"], visible),
    { rows: 2, cols: 2 },
    "columns no longer in the sheet are not counted",
  );
});

test("frozen rows persist per sheet and drop the default", async () => {
  const { rowsFor, withRows, parseRowStore, FROZEN_ROWS_KEY } = await import("../src/lib/frozenpane.ts");
  let store = withRows({}, "orders.csv", 2);
  store = withRows(store, "big.csv", 9);
  assert.equal(rowsFor(store, "orders.csv"), 2);
  assert.equal(rowsFor(store, "big.csv"), 5, "clamped to the largest offered count");
  store = withRows(store, "big.csv", 0);
  assert.deepEqual(Object.keys(store), ["orders.csv"]);
  assert.equal(rowsFor(store, "missing.csv"), 0);
  assert.deepEqual(parseRowStore(JSON.stringify({ "a.csv": 3, "b.csv": "x" })), { "a.csv": 3 });
  assert.deepEqual(parseRowStore("[]"), {});
  assert.equal(FROZEN_ROWS_KEY, "csvx.frozenrows.v1");
});
