// Every path that builds `set:` operations must refuse a value it cannot encode, because
// operations are joined with `;`: `a;b` would become the write `a` plus the fragment `b`.
import test from "node:test";
import assert from "node:assert/strict";
import { buildPastePlan } from "../src/lib/paste.ts";
import { rangeOps } from "../src/lib/ranges.ts";
import { setCellOps } from "../src/lib/api.ts";

test("the single-cell path refuses a value with a semicolon or a newline", () => {
  assert.equal(setCellOps(0, "amount", "10"), "set:1:amount:10");
  assert.equal(setCellOps(3, "note", "a;b"), null);
  assert.equal(setCellOps(3, "note", "two\nlines"), null);
  // A colon is part of the value, not a separator.
  assert.equal(setCellOps(0, "time", "10:30"), "set:1:time:10:30");
});

test("all three builders agree on what they refuse", () => {
  const range = rangeOps([{ row: 0, col: 0 }], ["a"], "x;y");
  assert.equal(range, null, "range path");
  const paste = buildPastePlan("x;y", 0, 0, ["a"], 10);
  assert.ok(paste.error, "paste path");
  assert.match(paste.error, /分号/);
  assert.equal(setCellOps(0, "a", "x;y"), null, "single-cell path");
});
