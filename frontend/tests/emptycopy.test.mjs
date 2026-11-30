// Empty-share copy: percent maths, text and label.
import test from "node:test";
import assert from "node:assert/strict";
import { emptyCopyLabel, emptyCopyText, emptyShare, shareText } from "../src/lib/emptycopy.ts";

const row = { name: "city", kind: "text", empty: 12, distinct: 4, sampled: 5000, top: [] };

test("the share is a percentage of the sampled rows", () => {
  assert.equal(emptyShare(12, 5000), 0.24);
  assert.equal(shareText(12, 5000), "0.24%");
  assert.equal(emptyShare(0, 5000), 0);
  assert.equal(emptyShare(5, 0), null);
  assert.equal(shareText(5, 0), "—");
});

test("copy text carries column, count and share", () => {
  assert.equal(emptyCopyText(row, 5000), "city\t12\t0.24%");
  assert.equal(emptyCopyLabel(row), "复制空值（12）");
});
