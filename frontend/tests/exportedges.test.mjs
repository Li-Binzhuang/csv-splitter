// What the export screens must say before the click.
import test from "node:test";
import assert from "node:assert/strict";
import { exportEdge, partCount, partWarning } from "../src/lib/exportedges.ts";

test("an empty filter exports a header-only file, and says so", () => {
  const edge = exportEdge({ matched: 0, hasFilter: true });
  assert.match(edge.warn, /只有表头/);
  assert.match(edge.warn, /筛选/);
  assert.ok(edge.blocked.length > 0, "splitting an empty export is pointless");
});

test("an empty table without a filter says the same thing without blaming the filter", () => {
  const edge = exportEdge({ matched: 0, hasFilter: false });
  assert.match(edge.warn, /只有表头/);
  assert.ok(!edge.warn.includes("筛选"), edge.warn);
});

test("a normal export has nothing to warn about", () => {
  assert.deepEqual(exportEdge({ matched: 1200, hasFilter: true }), { warn: "", blocked: "" });
  assert.deepEqual(exportEdge({ matched: null, hasFilter: true }), { warn: "", blocked: "" });
});

test("the split count is the ceiling of rows over the per-file limit", () => {
  assert.equal(partCount(1200), 1);
  assert.equal(partCount(250_000), 3);
  assert.equal(partCount(0), 0);
  assert.equal(partCount(null), 0);
});

test("only large splits get a sentence, and the big one says what to do", () => {
  assert.equal(partWarning(3), "");
  assert.match(partWarning(25), /25 个文件/);
  assert.match(partWarning(240), /240 个文件/);
  assert.match(partWarning(240), /提高每卷行数/);
});
