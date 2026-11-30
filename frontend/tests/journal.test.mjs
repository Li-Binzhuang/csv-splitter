// Journal view: labels come from the backend's operations and booleans.
import test from "node:test";
import assert from "node:assert/strict";
import { journalSummary, lastOperation, operationLines, redoLines } from "../src/lib/journal.ts";

const journal = {
  operations: [
    { tag: "set", description: "set row 1 'city' = 'berlin'" },
    { tag: "set", description: "set row 2 'city' = 'paris'" },
  ],
  redo: [{ tag: "set", description: "undoable" }],
  canUndo: true,
  canRedo: true,
};

test("each applied operation becomes tag + description", () => {
  assert.deepEqual(operationLines(journal), [
    "set: set row 1 'city' = 'berlin'",
    "set: set row 2 'city' = 'paris'",
  ]);
});

test("redo lines are separate from applied lines", () => {
  assert.deepEqual(redoLines({ ...journal, operations: [] }), ["set: undoable"]);
});

test("summary reflects the backend booleans", () => {
  assert.equal(journalSummary(journal), "2 op(s) · can undo · 1 redoable");
  assert.equal(journalSummary({ operations: [], redo: [], canUndo: false, canRedo: false }), "0 op(s)");
});

test("the last operation is the newest edit", () => {
  assert.equal(lastOperation(journal), "set row 2 'city' = 'paris'");
  assert.equal(lastOperation({ ...journal, operations: [] }), "");
});
