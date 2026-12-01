// Empty results keep the active sort visible.
import test from "node:test";
import assert from "node:assert/strict";
import { emptyClauseSortCount, emptyClauseSortNote, emptySortNote, emptySortNoteCount, emptySortSummary, emptySortSummaryCount } from "../src/lib/favemptysort.ts";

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

test("sort note merges name and clause modes", () => {
  assert.match(emptySortSummary("az", false), /A→Z/);
  assert.match(emptySortSummary("za", false), /Z→A/);
  assert.match(emptySortSummary(null, true), /条件数/);
  assert.equal(emptySortSummary(null, false), "");
  assert.equal(emptySortSummaryCount(null, false), 0);
  assert.equal(emptySortSummaryCount("az", false), 1);
});
