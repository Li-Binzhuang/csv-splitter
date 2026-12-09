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

// A single download carries at most EXPORT_LIMIT rows. Past that the file is a prefix and the
// reader cannot tell, so the link has to say it and point at 分卷导出.
test("an export larger than one download says so", () => {
  const big = exportEdge({ matched: 181_818, hasFilter: true });
  assert.match(big.warn, /181,818 行/);
  assert.match(big.warn, /100,000 行/);
  assert.match(big.warn, /分卷导出/);
  // Exactly at the cap still fits in one file, so nothing to warn about.
  assert.equal(exportEdge({ matched: 100_000, hasFilter: false }).warn, "");
  // The zero-row message keeps its own words.
  assert.match(exportEdge({ matched: 0, hasFilter: true }).warn, /只有表头/);
});

// A deleted sheet answers 400 with a real sentence. Only treating 422 as readable turned it into
// "HTTP 400" — the one thing a reader cannot act on.
test("any refusal body is read, not just 422", async () => {
  const { exportRefusalText } = await import("../src/lib/api.ts");
  const body = JSON.stringify({
    error: "no such file inside the served directory",
    hint: "pass path=<relative path inside the served directory>",
  });
  const text = exportRefusalText(400, body);
  assert.match(text, /文件不在服务目录/);
  assert.equal(exportRefusalText(200, "{}"), null);
});
