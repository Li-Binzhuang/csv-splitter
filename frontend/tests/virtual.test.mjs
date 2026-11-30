// Pure virtual-scroll math: the browser only paints these rows, so the test
// pins the numbers a reviewer can compare against the implementation.
import test from "node:test";
import assert from "node:assert/strict";
import { ROW_HEIGHT, BLOCK_SIZE, visibleRange, blocksFor, blockOf, WindowCache } from "../src/lib/virtual.ts";

test("visible range covers only the viewport plus overscan", () => {
  const range = visibleRange(0, ROW_HEIGHT * 30, 120_000);
  assert.ok(range.to - range.from <= 30 + 20, `rendered ${range.to - range.from} rows`);
  assert.equal(range.topPad, 0);
  assert.equal(range.totalHeight, 120_000 * ROW_HEIGHT);
  assert.equal(range.bottomPad, range.totalHeight - range.to * ROW_HEIGHT);
});

test("deep scroll keeps a small paint set", () => {
  const scrollTop = 100_000 * ROW_HEIGHT;
  const range = visibleRange(scrollTop, ROW_HEIGHT * 30, 120_000);
  assert.ok(range.from >= 99_990, `from=${range.from}`);
  assert.ok(range.to - range.from <= 50, `rendered ${range.to - range.from} rows`);
  assert.equal(range.topPad, range.from * ROW_HEIGHT);
  assert.equal(range.bottomPad, range.totalHeight - range.to * ROW_HEIGHT, "spacer covers the rest");
});

test("visible range is clamped at both ends", () => {
  const atEnd = visibleRange(120_000 * ROW_HEIGHT, ROW_HEIGHT * 30, 120_000);
  assert.equal(atEnd.to, 120_000);
  const empty = visibleRange(0, 600, 0);
  assert.deepEqual([empty.from, empty.to, empty.totalHeight], [0, 0, 0]);
});

test("blocks align to the backend window size", () => {
  assert.equal(BLOCK_SIZE, 200);
  assert.equal(blockOf(0), 0);
  assert.equal(blockOf(199), 0);
  assert.equal(blockOf(200), 1);
  assert.deepEqual(blocksFor(150, 260), [0, 1]);
  assert.deepEqual(blocksFor(0, 0), []);
});

test("window cache is bounded and keeps the newest block", () => {
  const cache = new WindowCache(2);
  cache.set(0, [["a"]]);
  cache.set(1, [["b"]]);
  cache.set(2, [["c"]]);
  assert.equal(cache.size, 2);
  assert.equal(cache.get(0), undefined, "oldest block was evicted");
  assert.deepEqual(cache.get(1), [["b"]]);
  assert.deepEqual(cache.get(2), [["c"]]);
});
