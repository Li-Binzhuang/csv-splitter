// Empty results keep the active sort visible.
import test from "node:test";
import assert from "node:assert/strict";
import { emptyClauseSortCount, emptyClauseSortNote, emptySortNote, emptySortNoteCount } from "../src/lib/favemptysort.ts";

test("empty result reports the retained sort", () => {
  assert.match(emptySortNote("az"), /A→Z/);
  assert.match(emptySortNote("za"), /Z→A/);
  assert.equal(emptySortNote(null), "");
  assert.equal(emptySortNoteCount(null), 0);
  assert.equal(emptySortNoteCount("az"), 1);
});

test("empty result reports the clause-count sort", () => {
  assert.match(emptyClauseSortNote(true), /条件数降序/);
  assert.equal(emptyClauseSortNote(false), "");
  assert.equal(emptyClauseSortCount(true), 1);
});
