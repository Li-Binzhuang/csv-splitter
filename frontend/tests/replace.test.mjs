// Batch fill ops: 1-based rows from /search, `;` join, `;` in values refused.
import test from "node:test";
import assert from "node:assert/strict";
import { MAX_REPLACE_ROWS, replaceOps } from "../src/lib/replace.ts";

test("each matched row becomes one set op", () => {
  assert.equal(
    replaceOps([1, 3, 7], "city", "berlin"),
    "set:1:city:berlin;set:3:city:berlin;set:7:city:berlin",
  );
});

test("no matched rows is an empty batch, not null", () => {
  assert.equal(replaceOps([], "city", "x"), "");
  assert.equal(replaceOps([], "", "x"), null, "a missing column is invalid");
});

test("values containing the op separator are refused", () => {
  assert.equal(replaceOps([1], "city", "a;b"), null);
  assert.equal(replaceOps([1], "city", "ok:with:colons"), "set:1:city:ok:with:colons");
});

test("row count is capped", () => {
  const rows = Array.from({ length: MAX_REPLACE_ROWS + 10 }, (_, i) => i + 1);
  const ops = replaceOps(rows, "city", "x");
  assert.equal(ops.split(";").length, MAX_REPLACE_ROWS);
});
