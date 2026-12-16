import test from "node:test";
import assert from "node:assert/strict";
import { selectionClearedByViewChange } from "../src/lib/viewchange.ts";

test("the notice says the selection is gone and what to do", () => {
  const line = selectionClearedByViewChange();
  assert.match(line, /选择已清除/);
  assert.match(line, /重新选/);
});
