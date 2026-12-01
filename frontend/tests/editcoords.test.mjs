// Edit coordinates: never write to a row we cannot name.
import test from "node:test";
import assert from "node:assert/strict";
import { editCoordinateProblem } from "../src/lib/editcoords.ts";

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

test("an unmapped compound filter blocks the edit", () => {
  const reason = editCoordinateProblem({ mapped: false, filtered: true, ordered: false });
  assert.ok(reason && reason.includes("复合"));
});
