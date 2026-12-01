// Frozen-row hint: label and count.
import test from "node:test";
import assert from "node:assert/strict";
import { freezeCount, freezeField, freezeLabel } from "../src/lib/freezehint.ts";

test("freeze hint names the pinned row count", () => {
  assert.equal(freezeLabel(0), "未冻结行");
  assert.equal(freezeLabel(2), "冻结 2 行");
  assert.equal(freezeField(2), "冻结 2 行");
  assert.equal(freezeCount(2), 2);
  assert.equal(freezeCount([0, 1]), 2);
});
