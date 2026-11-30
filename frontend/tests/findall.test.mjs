// Find-all list: limits, summary and 1-based labels.
import test from "node:test";
import assert from "node:assert/strict";
import { findAllList, findAllSummary, findRowLabel } from "../src/lib/findall.ts";

test("the list is capped and reports how many were omitted", () => {
  const hits = Array.from({ length: 120 }, (_, index) => index + 3);
  const list = findAllList(hits, 10);
  assert.deepEqual(list.rows.slice(0, 3), [3, 4, 5]);
  assert.equal(list.shown, 10);
  assert.equal(list.total, 120);
  assert.equal(list.omitted, 110);
});

test("the summary says when it is showing only the first page", () => {
  assert.equal(findAllSummary(findAllList([])), "no hit rows");
  assert.equal(findAllSummary(findAllList([1, 2, 3])), "3 hit row(s)");
  assert.match(findAllSummary(findAllList([1, 2, 3], 2)), /showing the first 2/);
});

test("a truncated search never claims an exact total", () => {
  const list = findAllList([1, 2, 3], 2);
  assert.match(findAllSummary(list, true), /≥ 3 hit row\(s\)/);
});

test("labels are 1-based like the row gutter", () => {
  assert.equal(findRowLabel(0), "row 1");
  assert.equal(findRowLabel(41), "row 42");
});
