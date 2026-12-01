// Suggested named-view name is unique and non-empty.
import test from "node:test";
import assert from "node:assert/strict";
import { hasSuggestedName, suggestViewName } from "../src/lib/viewdefault.ts";

test("view default name skips used names", () => {
  assert.equal(suggestViewName([]), "视图 1");
  assert.equal(suggestViewName(["视图 1", "视图 2"]), "视图 3");
  assert.equal(suggestViewName(["A"]), "视图 1");
  assert.equal(hasSuggestedName("视图 1"), true);
});
