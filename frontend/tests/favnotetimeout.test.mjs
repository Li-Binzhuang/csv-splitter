// Copy notice auto-clear timing.
import test from "node:test";
import assert from "node:assert/strict";
import { FAV_NOTICE_MS, noticeExpired } from "../src/lib/favnotetimeout.ts";

test("copy notice clears after three seconds", () => {
  assert.equal(FAV_NOTICE_MS, 3000);
  assert.equal(noticeExpired(2999), false);
  assert.equal(noticeExpired(3000), true);
});
