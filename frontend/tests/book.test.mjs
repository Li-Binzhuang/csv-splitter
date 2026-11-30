// Book panel formatting: counts, sizes and a compact summary.
import test from "node:test";
import assert from "node:assert/strict";
import { formatBytes, formatCount, summarizeBook } from "../src/lib/book.ts";

const book = {
  root: "/tmp",
  sheets: [{ name: "smoke.csv", path: "/tmp/smoke.csv", rows: 6003, columns: 3, edits: 0 }],
  hidden: 0,
  total: 1,
  truncated: false,
  unreadable: [],
};

test("counts render or dash", () => {
  assert.equal(formatCount(6003), "6,003");
  assert.equal(formatCount(null), "—");
  assert.equal(formatCount(undefined), "—");
});

test("bytes pick a readable unit", () => {
  assert.equal(formatBytes(900), "900 B");
  assert.equal(formatBytes(2048), "2.0 kB");
  assert.equal(formatBytes(5 * 1024 * 1024), "5.0 MB");
  assert.equal(formatBytes(undefined), "—");
  assert.equal(formatBytes(0), "—");
});

test("summary mentions hidden and unreadable only when present", () => {
  assert.equal(summarizeBook(book), "1 sheet(s)");
  assert.equal(
    summarizeBook({ ...book, hidden: 2, truncated: true, unreadable: [{ path: "x", error: "bad" }] }),
    "1 sheet(s) · 2 hidden · truncated · 1 unreadable",
  );
});
