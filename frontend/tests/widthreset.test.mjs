// Width reset: count of cleared widths and notice.
import test from "node:test";
import assert from "node:assert/strict";
import { resetWidthCount, widthResetNotice, widthResetSummary } from "../src/lib/widthreset.ts";

test("width reset reports one column per stored width", () => {
  const store = { "orders.csv": { id: 60, city: 120 }, "big.csv": { a: 80 } };
  assert.equal(resetWidthCount(store, "orders.csv"), 2);
  assert.equal(resetWidthCount(store, "none.csv"), 0);
  assert.equal(widthResetNotice(2), "2 列宽度已回到自适应");
  assert.equal(widthResetNotice(0), "列宽已是自适应");
  assert.match(widthResetSummary(), /手动列宽/);
});
