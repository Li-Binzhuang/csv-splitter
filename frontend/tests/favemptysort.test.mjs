// Empty results keep the active sort visible.
import test from "node:test";
import assert from "node:assert/strict";
import { emptySortNote, emptySortNoteCount } from "../src/lib/favemptysort.ts";

test("empty result reports the retained sort", () => {
  assert.match(emptySortNote("az"), /A→Z/);
  assert.match(emptySortNote("za"), /Z→A/);
  assert.equal(emptySortNote(null), "");
  assert.equal(emptySortNoteCount(null), 0);
  assert.equal(emptySortNoteCount("az"), 1);
});
