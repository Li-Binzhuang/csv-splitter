// Name highlighting splits matches from surrounding text.
import test from "node:test";
import assert from "node:assert/strict";
import { highlightCount, highlightName, highlightTotal, highlightTotalLabel } from "../src/lib/favhighlight.ts";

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

test("highlight total counts visible matches", () => {
  const favs = [{ name: "top orders" }, { name: "order cities" }];
  assert.equal(highlightTotal(favs, "ord"), 2);
  assert.equal(highlightTotal(favs, ""), 0);
  assert.equal(highlightTotalLabel(2, "ord"), "高亮 2 处");
  assert.equal(highlightTotalLabel(0, "ord"), "高亮 0 处（无命中）");
  assert.equal(highlightTotalLabel(0, ""), "");
});
