// Locked widths: list, count and badge title.
import test from "node:test";
import assert from "node:assert/strict";
import { lockBadgeTitle, lockedCount, lockedWidths } from "../src/lib/widthlock.ts";

test("locked width badge count equals stored widths", () => {
  const store = { "orders.csv": { id: 60, city: 120 } };
  assert.deepEqual(lockedWidths(store, "orders.csv"), [
    { column: "city", width: 120 },
    { column: "id", width: 60 },
  ]);
  assert.equal(lockedCount(store, "orders.csv"), 2);
  assert.equal(lockedCount(store, "big.csv"), 0);
  assert.match(lockBadgeTitle("city"), /已锁定/);
});
