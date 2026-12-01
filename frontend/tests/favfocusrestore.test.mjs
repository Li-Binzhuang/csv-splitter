// Focus restoration target after closing the favourites dialog.
import test from "node:test";
import assert from "node:assert/strict";
import { restoreFocusCount, restoreFocusTarget } from "../src/lib/favfocusrestore.ts";

test("closing favourites restores focus to the grid once", () => {
  assert.equal(restoreFocusTarget(), "grid");
  assert.equal(restoreFocusCount(), 1);
});
