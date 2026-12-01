// Page setup: page count maths, which rows/columns end a page, and the store that
// remembers the setup per sheet.
import test from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_PAGE_SETUP,
  normalizeSetup,
  pageCount,
  pageOf,
  pageSummary,
  parseSetupStore,
  breaksInWindow,
  colBreaks,
  endsColPage,
  endsRowPage,
  rowBreaks,
  setupFor,
  withSetup,
} from "../src/lib/pagination.ts";

const setup = (rowsPerPage, colsPerPage, showLines = true) => ({
  rowsPerPage,
  colsPerPage,
  showLines,
});

// Acceptance for area EX: pages = ceil(rows / rowsPerPage) × ceil(cols / colsPerPage).
test("the page count is rows-pages times column-pages", () => {
  assert.equal(pageCount(1, 1, setup(40, 8)), 1);
  assert.equal(pageCount(40, 8, setup(40, 8)), 1, "exactly one full page");
  assert.equal(pageCount(41, 8, setup(40, 8)), 2, "one extra row starts a second page");
  assert.equal(pageCount(20120, 6, setup(10, 2)), 2012 * 3);
  assert.equal(pageCount(0, 0, setup(10, 2)), 1, "an empty sheet still prints one page");
  assert.equal(pageCount(600, 120, setup(200, 40)), 3 * 3, "3 row pages × 3 column pages");
});

test("row and column breaks sit at every page boundary, not past the end", () => {
  assert.deepEqual(rowBreaks(25, 10), [9, 19]);
  assert.deepEqual(rowBreaks(20, 10), [9], "a break at the very last row is not drawn");
  assert.deepEqual(rowBreaks(9, 10), []);
  assert.deepEqual(colBreaks(6, 2), [1, 3]);
  assert.deepEqual(colBreaks(4, 2), [1]);
  assert.deepEqual(colBreaks(2, 2), []);
});

test("endsRowPage / endsColPage agree with the break lists", () => {
  for (let row = 0; row < 30; row += 1) {
    assert.equal(endsRowPage(row, 10), (row + 1) % 10 === 0, `row ${row}`);
  }
  for (let col = 0; col < 9; col += 1) {
    assert.equal(endsColPage(col, 3), (col + 1) % 3 === 0, `col ${col}`);
  }
  assert.equal(endsRowPage(9, 0), false, "a zero page size never ends a page");
});

test("the window helper returns exactly the visible breaks", () => {
  assert.deepEqual(breaksInWindow(0, 30, 10), [9, 19, 29]);
  assert.deepEqual(breaksInWindow(12, 22, 10), [19]);
  assert.deepEqual(breaksInWindow(20, 20, 10), []);
  assert.deepEqual(breaksInWindow(0, 0, 10), []);
});

test("a cell reports which page it is on", () => {
  const config = setup(10, 2);
  assert.deepEqual(pageOf(0, 0, config, 6), { pageRow: 1, pageCol: 1, page: 1 });
  assert.deepEqual(pageOf(10, 0, config, 6), { pageRow: 2, pageCol: 1, page: 4 }, "3 column pages per band");
  assert.deepEqual(pageOf(9, 1, config, 6), { pageRow: 1, pageCol: 1, page: 1 });
  assert.deepEqual(pageOf(19, 3, config, 6), { pageRow: 2, pageCol: 2, page: 5 });
});

test("the summary reads in words", () => {
  assert.equal(pageSummary(20120, 6, setup(10, 2)), "共 6,036 页 · 第 1 页 · 每页 10 行 × 2 列");
  assert.match(pageSummary(41, 8, setup(40, 8)), /共 2 页/);
});

test("setups are clamped to sane bounds", () => {
  assert.deepEqual(normalizeSetup({ rowsPerPage: 0, colsPerPage: 999 }), {
    rowsPerPage: 5,
    colsPerPage: 40,
    showLines: false,
  });
  assert.deepEqual(normalizeSetup(null), DEFAULT_PAGE_SETUP);
  assert.deepEqual(normalizeSetup({ rowsPerPage: Number.NaN }).rowsPerPage, 40);
  assert.equal(normalizeSetup({ colsPerPage: 2.6 }).colsPerPage, 3, "rounded");
});

test("the store is per sheet and drops the default entry", () => {
  let store = withSetup({}, "orders.csv", setup(10, 2));
  store = withSetup(store, "big.csv", setup(20, 4, false));
  assert.equal(setupFor(store, "orders.csv").rowsPerPage, 10);
  assert.equal(setupFor(store, "big.csv").showLines, false);
  store = withSetup(store, "big.csv", DEFAULT_PAGE_SETUP);
  assert.deepEqual(Object.keys(store), ["orders.csv"], "default leaves no key");
  assert.deepEqual(setupFor(store, "missing.csv"), DEFAULT_PAGE_SETUP);
});

test("stored setups parse defensively", () => {
  assert.deepEqual(parseSetupStore(null), {});
  assert.deepEqual(parseSetupStore("not json"), {});
  assert.deepEqual(parseSetupStore("[]"), {});
  const parsed = parseSetupStore(
    JSON.stringify({ "a.csv": { rowsPerPage: 12, colsPerPage: 3, showLines: true }, "b.csv": 5 }),
  );
  assert.deepEqual(Object.keys(parsed), ["a.csv"]);
  assert.deepEqual(parsed["a.csv"], { rowsPerPage: 12, colsPerPage: 3, showLines: true });
});
