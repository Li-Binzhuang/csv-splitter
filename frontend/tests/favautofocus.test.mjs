// Initial focus target for the favourites dialog.
import test from "node:test";
import assert from "node:assert/strict";
import { autofocusCount, initialFocusField } from "../src/lib/favautofocus.ts";

test("dialog autofocuses the save-name field once", () => {
  assert.equal(initialFocusField(), "name");
  assert.equal(autofocusCount(), 1);
});
