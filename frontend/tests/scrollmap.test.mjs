// Compressed scrolling: the browser caps one scroll container at 33,554,430 px, so a
// 5,000,000-row sheet cannot be 122,500,000 px tall. These are the numbers a reviewer
// can compare against DataTable: the identity map below the cap, the remap above it.
import test from "node:test";
import assert from "node:assert/strict";
import {
  MAX_SCROLL,
  compressedRange,
  contentHeight,
  isCompressed,
  rowFromScrollTop,
  scrollStep,
  scrollTopForRow,
} from "../src/lib/scrollmap.ts";

// big.csv: 5,000,000 rows, 24.5 px each (the height the grid measures in the browser).
const ROW_HEIGHT = 24.5;
const BIG = 5_000_000;
// A file that still fits: 120,000 rows at 24 px is 2,880,000 px.
const SMALL = 120_000;
const SMALL_HEIGHT = 24;
// What Chrome actually allows; the reason this map exists at all.
const BROWSER_CAP = 33_554_430;
// One frame of rows: 640 px of viewport at 24.5 px, plus the grid's overscan.
const PAINTED = Math.ceil(640 / ROW_HEIGHT) + 10;

test("① below the cap the map is the identity", () => {
  assert.equal(isCompressed(SMALL, SMALL_HEIGHT), false);
  assert.equal(contentHeight(SMALL, SMALL_HEIGHT), 2_880_000);
  assert.equal(scrollStep(SMALL, SMALL_HEIGHT), SMALL_HEIGHT);
  for (const row of [0, 1, 37, 999, 59_999, SMALL - 1]) {
    assert.equal(scrollTopForRow(row, SMALL, SMALL_HEIGHT), row * SMALL_HEIGHT, `row ${row}`);
    assert.equal(rowFromScrollTop(row * SMALL_HEIGHT, SMALL, SMALL_HEIGHT), row, `row ${row}`);
  }
  // A fraction of a row is the row it sits in — the old floor(scrollTop / rowHeight).
  assert.equal(rowFromScrollTop(100 * SMALL_HEIGHT + 23.9, SMALL, SMALL_HEIGHT), 100);
  // The shape DataTable still buys from visibleRange below the cap: same rows, same spacers.
  const range = compressedRange(100 * SMALL_HEIGHT, 640, SMALL, SMALL_HEIGHT);
  assert.equal(range.from, 100);
  assert.equal(range.topPad, 2400, "the top spacer is the row offset");
  assert.equal(range.to - range.from, Math.ceil(640 / SMALL_HEIGHT) + 10);
});

test("② five million rows put MAX_SCROLL on the last row", () => {
  assert.equal(contentHeight(BIG, ROW_HEIGHT), 122_500_000);
  assert.ok(contentHeight(BIG, ROW_HEIGHT) > BROWSER_CAP, "the real cap is exceeded");
  assert.equal(isCompressed(BIG, ROW_HEIGHT), true);
  assert.ok(MAX_SCROLL <= BROWSER_CAP, "MAX_SCROLL stays under the browser cap");
  assert.equal(rowFromScrollTop(MAX_SCROLL, BIG, ROW_HEIGHT), BIG - 1);
  assert.equal(scrollTopForRow(BIG - 1, BIG, ROW_HEIGHT), MAX_SCROLL);
  assert.equal(rowFromScrollTop(0, BIG, ROW_HEIGHT), 0);
  // The bug: the raw height mapping could only reach row 1,369,568 of 5,000,000 (27%).
  const oldReach = Math.floor(BROWSER_CAP / ROW_HEIGHT);
  assert.equal(oldReach, 1_369_568);
  assert.ok(oldReach / BIG < 0.28, `the old map reached ${oldReach / BIG}`);
});

test("③ more scroll never moves back up to an earlier row", () => {
  let previous = -1;
  for (let index = 0; index <= 5_000; index += 1) {
    const row = rowFromScrollTop((index / 5_000) * MAX_SCROLL, BIG, ROW_HEIGHT);
    assert.ok(row >= previous, `row went backwards at ${index}: ${row} < ${previous}`);
    assert.ok(row <= BIG - 1, `row ${row} ran past the sheet`);
    previous = row;
  }
  // The same, a quarter pixel at a time, where rows are only a fraction of a pixel apart.
  let fine = -1;
  for (let top = 10_000_000; top < 10_000_500; top += 0.25) {
    const row = rowFromScrollTop(top, BIG, ROW_HEIGHT);
    assert.ok(row >= fine, `${top} went back to ${row} from ${fine}`);
    fine = row;
  }
  // And below the cap, where a row owns exactly its own pixels.
  for (let row = 0; row < 500; row += 1) {
    assert.equal(rowFromScrollTop(row * SMALL_HEIGHT + 0.5, SMALL, SMALL_HEIGHT), row);
  }
});

test("④ the round trip loses less than one row", () => {
  for (const row of [0, 1, 2, 999, 1_000_000, BIG - 2, BIG - 1]) {
    const top = scrollTopForRow(row, BIG, ROW_HEIGHT);
    const back = rowFromScrollTop(top, BIG, ROW_HEIGHT);
    assert.ok(Math.abs(back - row) <= 1, `row ${row} came back as ${back}`);
  }
  // The other direction: a scroll offset maps to a row that maps back within one row's pixels.
  const step = scrollStep(BIG, ROW_HEIGHT);
  assert.ok(Math.abs(step - MAX_SCROLL / (BIG - 1)) < 1e-9);
  for (const ratio of [0, 0.001, 0.27, 0.5, 0.9, 0.999, 1]) {
    const top = ratio * MAX_SCROLL;
    const row = rowFromScrollTop(top, BIG, ROW_HEIGHT);
    const back = scrollTopForRow(row, BIG, ROW_HEIGHT);
    assert.ok(Math.abs(back - top) <= step + 1e-6, `${top} → ${row} → ${back}`);
  }
});

test("⑤ the scroll bar covers every row and stays under the cap", () => {
  // The scale a compressed grid applies: 122,500,000 px of rows into 33,000,000 px.
  const full = BIG * ROW_HEIGHT;
  const scale = full / MAX_SCROLL;
  assert.ok(scale > 3.7, `scale ${scale}`);
  assert.ok(full / scale <= MAX_SCROLL);
  assert.ok(full > MAX_SCROLL, "the sheet really is compressed");
  // The budget: the scroll space plus one screen, so the bottom of the scrollbar
  // (`content - viewport` px) lands on the last page of rows.
  const page = Math.floor(640 / ROW_HEIGHT);
  const target = BIG - 1 - page;
  const budget = Math.min(MAX_SCROLL, (MAX_SCROLL * (target + 0.5)) / (BIG - 1)) + 640;
  assert.ok(budget > MAX_SCROLL);
  assert.ok(budget < BROWSER_CAP, `budget ${budget} stays under the browser cap`);
  // The invariant: top spacer + painted rows + bottom spacer is the same number at every
  // scroll offset, so the thumb does not move while the window slides.
  for (const top of [0, 24.5, MAX_SCROLL / 2]) {
    const range = compressedRange(top, 640, BIG, ROW_HEIGHT);
    const painted = (range.to - range.from) * ROW_HEIGHT;
    assert.equal(range.topPad, top);
    assert.equal(range.bottomPad, budget - top - painted);
    assert.equal(range.topPad + painted + range.bottomPad, budget);
    assert.equal(range.from, rowFromScrollTop(top, BIG, ROW_HEIGHT));
    assert.equal(range.to - range.from, PAINTED, "only the viewport plus overscan is painted");
    assert.equal(range.totalHeight, budget);
  }
  // Dragged all the way down, the last page ends on the last row of the file.
  const bottom = compressedRange(budget - 640, 640, BIG, ROW_HEIGHT);
  assert.equal(bottom.to, BIG, "the final window ends on the last row");
  assert.equal(bottom.bottomPad, 0);
  assert.ok(bottom.from + Math.ceil(640 / ROW_HEIGHT) >= BIG, `the last page starts at ${bottom.from}`);
  assert.equal(compressedRange(0, 640, BIG, ROW_HEIGHT).from, 0, "the first row is at offset 0");
  // A sticky header hides part of the viewport. Without knowing that, the budget puts the
  // end of the scrollbar one header short of the bottom and the last row floats.
  const pinned = 34;
  const rowRoom = 640 - pinned;
  const lastPage = Math.max(0, BIG - 1 - Math.floor(rowRoom / ROW_HEIGHT));
  const end = Math.min(MAX_SCROLL, (MAX_SCROLL * (lastPage + 0.5)) / (BIG - 1));
  const pinnedBottom = compressedRange(end, 640, BIG, ROW_HEIGHT, { pinned });
  assert.equal(pinnedBottom.from, lastPage);
  assert.equal(pinnedBottom.to, BIG);
  assert.ok(
    (pinnedBottom.to - pinnedBottom.from) * ROW_HEIGHT >= rowRoom,
    "the last page fills the row area, not just part of it",
  );
});

test("degenerate input never yields NaN or a negative pad", () => {
  assert.equal(rowFromScrollTop(Number.NaN, BIG, ROW_HEIGHT), 0);
  assert.equal(rowFromScrollTop(-500, SMALL, SMALL_HEIGHT), 0);
  assert.equal(rowFromScrollTop(0, 0, SMALL_HEIGHT), 0);
  assert.equal(scrollTopForRow(-3, SMALL, SMALL_HEIGHT), 0);
  assert.equal(scrollTopForRow(Number.NaN, SMALL, SMALL_HEIGHT), 0);
  assert.equal(scrollTopForRow(0, 0, SMALL_HEIGHT), 0);
  assert.equal(scrollTopForRow(BIG + 10, BIG, ROW_HEIGHT), MAX_SCROLL);
  assert.equal(contentHeight(0, SMALL_HEIGHT), 0);
  assert.equal(contentHeight(BIG, Number.NaN), 0);
  assert.equal(isCompressed(0, SMALL_HEIGHT), false);
  assert.equal(scrollStep(0, SMALL_HEIGHT), SMALL_HEIGHT);
  const range = compressedRange(Number.NaN, 0, BIG, ROW_HEIGHT);
  assert.equal(range.from, 0);
  assert.ok(range.bottomPad >= 0);
});

test("a compressed sheet says so, and a normal one says nothing", async () => {
  const { compressionNote } = await import("../src/lib/scrollmap.ts");
  assert.equal(compressionNote(300, 24.5), null, "300 行的表不需要解释");
  const note = compressionNote(3_000_000, 24.5);
  // 3,000,000 * 24.5 = 73,500,000 px wanted vs 33,000,000 reachable → ~2.2×.
  assert.match(String(note), /覆盖约 2\.2 倍的行/, String(note));
  assert.match(String(note), /拖到底即末行/, String(note));
});

// Jumping to a row and reading it back must land on that row, not the one before it.
// `scrollTopForRow` used `row * scrollStep(...)` while `rowFromScrollTop` divides by
// MAX_SCROLL, so the two were only approximately inverse: asking for row 1,000,000 put
// 999,999 at the top of the viewport.
test("a jump lands on the row that was asked for", async () => {
  const { MAX_SCROLL, rowFromScrollTop, scrollTopForRow } = await import("../src/lib/scrollmap.ts");
  const total = 5_000_000;
  const rowHeight = 25;
  for (const row of [0, 1, 999, 1_000_000, 2_500_000, 4_000_000, total - 1]) {
    assert.equal(rowFromScrollTop(scrollTopForRow(row, total, rowHeight), total, rowHeight), row, `row ${row}`);
  }
  assert.equal(scrollTopForRow(total - 1, total, rowHeight), MAX_SCROLL, "the last row owns the end");
  assert.equal(rowFromScrollTop(MAX_SCROLL, total, rowHeight), total - 1);
});
