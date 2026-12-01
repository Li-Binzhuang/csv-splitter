// Success notices auto-clear, errors persist.
import test from "node:test";
import assert from "node:assert/strict";
import { persistentNoticeCount, shouldAutoClear } from "../src/lib/favnoticestate.ts";

test("errors persist while success clears", () => {
  assert.equal(shouldAutoClear(false), true);
  assert.equal(shouldAutoClear(true), false);
  assert.equal(persistentNoticeCount(true), 1);
  assert.equal(persistentNoticeCount(false), 0);
});
