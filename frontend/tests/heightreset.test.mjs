// Height reset notice reflects whether a manual height existed.
import test from "node:test";
import assert from "node:assert/strict";
import { heightResetDone, heightResetNotice } from "../src/lib/heightreset.ts";

test("height reset reports the cleared height", () => {
  assert.equal(heightResetNotice(null), "行高已是默认");
  assert.equal(heightResetNotice(41), "行高已恢复默认（原 41px）");
  assert.equal(heightResetDone(41), true);
  assert.equal(heightResetDone(null), false);
});
