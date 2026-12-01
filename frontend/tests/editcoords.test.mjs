// Edit coordinates: never write to a row we cannot name.
import test from "node:test";
import assert from "node:assert/strict";
import { editCoordinateAdvice, editCoordinateProblem } from "../src/lib/editcoords.ts";

test("a plain view edits in place", () => {
  assert.equal(editCoordinateProblem({ mapped: false, filtered: false, ordered: false }), null);
});

test("a mapped page row edits even when filtered", () => {
  assert.equal(editCoordinateProblem({ mapped: true, filtered: true, ordered: false }), null);
});

test("a sort blocks the edit and says how to fix it", () => {
  const reason = editCoordinateProblem({ mapped: false, filtered: false, ordered: true });
  assert.ok(reason && reason.includes("排序"));
});

test("an unmapped filter blocks the edit and points at the cause", () => {
  const reason = editCoordinateProblem({ mapped: false, filtered: true, ordered: false });
  assert.ok(reason && reason.includes("精确文件行"));
});


test("a refusal names the view and offers the one click that fixes it", () => {
  const advice = editCoordinateAdvice({ mapped: false, filtered: true, ordered: true });
  assert.ok(advice);
  assert.equal(advice.fix, "clear-filter");
  assert.match(advice.message, /排序\+筛选/);
  assert.match(advice.message, /清除排序\+筛选/);
});

test("a plain filtered view offers the same way out", () => {
  const advice = editCoordinateAdvice({ mapped: false, filtered: true, ordered: false });
  assert.ok(advice);
  assert.equal(advice.fix, "clear-filter");
  assert.match(advice.message, /筛选/);
});

test("a mapped view needs no advice at all", () => {
  assert.equal(editCoordinateAdvice({ mapped: true, filtered: true, ordered: true }), null);
});

test("the old string API still returns just the sentence", () => {
  const state = { mapped: false, filtered: true, ordered: false };
  assert.equal(editCoordinateProblem(state), editCoordinateAdvice(state)?.message);
});
