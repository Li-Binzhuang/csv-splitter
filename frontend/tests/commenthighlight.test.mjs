// Comment highlighting: parts split case-insensitively, hit count.
import test from "node:test";
import assert from "node:assert/strict";
import { highlightCount, highlightParts } from "../src/lib/commenthighlight.ts";

test("comment highlight splits matches and counts entries", () => {
  const parts = highlightParts("金额待核 amount", "amount");
  assert.deepEqual(parts, [
    { text: "金额待核 ", hit: false },
    { text: "amount", hit: true },
  ]);
  const twice = highlightParts("A1 x a1", "a1");
  assert.equal(twice.filter((part) => part.hit).length, 2);
  assert.deepEqual(highlightParts("plain", ""), [{ text: "plain", hit: false }]);
  assert.equal(highlightCount([{ text: "Amount" }, { text: "金额" }, { text: "x" }], "amount"), 1);
  assert.equal(highlightCount([{ text: "a" }], ""), 0);
});
