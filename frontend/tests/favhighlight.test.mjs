// Name highlighting splits matches from surrounding text.
import test from "node:test";
import assert from "node:assert/strict";
import { highlightCount, highlightName } from "../src/lib/favhighlight.ts";

test("search highlights matched name segments", () => {
  const parts = highlightName("top orders", "ord");
  assert.deepEqual(parts, [
    { text: "top ", hit: false },
    { text: "ord", hit: true },
    { text: "ers", hit: false },
  ]);
  assert.deepEqual(highlightName("top orders", ""), [{ text: "top orders", hit: false }]);
  assert.equal(highlightCount("ord"), 1);
  assert.equal(highlightCount(""), 0);
});
