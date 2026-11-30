// Column notes: parse, set/remove, path filtering and count.
import test from "node:test";
import assert from "node:assert/strict";
import {
  COL_NOTES_V1,
  columnNotesFor,
  notesCount,
  noteSummary,
  parseColumnNotes,
  setColumnNote,
} from "../src/lib/colnotes.ts";

test("notes round-trip and empty text removes", () => {
  const store = setColumnNote(parseColumnNotes(null), "orders.csv", "amount", "金额（元）");
  const back = parseColumnNotes(JSON.stringify(store));
  assert.equal(columnNotesFor(back, "orders.csv").amount, "金额（元）");
  assert.equal(notesCount(columnNotesFor(back, "orders.csv")), 1);
  assert.equal(notesCount(columnNotesFor(back, "big.csv")), 0);
  const cleared = setColumnNote(back, "orders.csv", "amount", "  ");
  assert.equal(columnNotesFor(cleared, "orders.csv").amount, undefined);
  assert.equal(COL_NOTES_V1, "csvx.colnotes.v1");
  assert.equal(noteSummary({ a: "x", b: "y" }), "2 列有说明");
});
