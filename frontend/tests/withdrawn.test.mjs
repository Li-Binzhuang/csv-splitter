// Undo is not erasure: the row stays, marked 已撤回, and the newest live edit is the one
// that a single undo takes back.
import test from "node:test";
import assert from "node:assert/strict";
import { describe, hasLiveEdit, markWithdrawn } from "../src/lib/activitylog.ts";

const base = [
  { kind: "edit", detail: "删除第 3 行（−1 行，1 处改动）", at: 1000 },
  { kind: "edit", detail: "删除第 8 行（−1 行，1 处改动）", at: 900 },
  { kind: "filter", detail: "筛选 city=CDMX", at: 800 },
];

test("undo marks exactly one row, the newest edit", () => {
  const next = markWithdrawn(base, 2000);
  assert.equal(next[0].withdrawnAt, 2000);
  assert.equal(next[1].withdrawnAt, undefined);
  assert.equal(next[2].withdrawnAt, undefined);
});

test("the marked row still says what happened, and that it was taken back", () => {
  const next = markWithdrawn(base, 2000);
  assert.match(describe(next[0]), /删除第 3 行/);
  assert.match(describe(next[0]), /已撤回/);
  assert.ok(!describe(next[1]).includes("已撤回"));
});

test("a second undo marks the next live edit, not the same one twice", () => {
  const once = markWithdrawn(base, 2000);
  const twice = markWithdrawn(once, 2100);
  assert.equal(twice[0].withdrawnAt, 2000);
  assert.equal(twice[1].withdrawnAt, 2100);
});

test("with nothing left to take back, undo does not invent a row", () => {
  const next = markWithdrawn([{ kind: "filter", detail: "筛选 city=CDMX", at: 10 }], 99);
  assert.deepEqual(next.map((entry) => entry.withdrawnAt), [undefined]);
  assert.equal(hasLiveEdit(next), false);
});
