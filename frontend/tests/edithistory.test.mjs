// Edit history: one entry per successful write, capped and labelled.
import test from "node:test";
import assert from "node:assert/strict";
import { EDIT_HISTORY_LIMIT, editLines, editSummary, pushEdit } from "../src/lib/edithistory.ts";

test("edit history keeps one entry per write", () => {
  let history = [];
  for (const address of ["A2", "B3", "C4"]) {
    history = pushEdit(history, { address, text: "x", at: "08:00" });
  }
  assert.equal(history.length, 3);
  assert.equal(editSummary(history), "最近 3 次单元格写入");
  assert.deepEqual(editLines(history), ["08:00 A2 ← x", "08:00 B3 ← x", "08:00 C4 ← x"]);
  for (let index = 0; index < 9; index += 1) {
    history = pushEdit(history, { address: `R${index}`, text: "y", at: "08:01" });
  }
  assert.equal(history.length, EDIT_HISTORY_LIMIT);
});
