// Overview reset: detection and the cleared view.
import test from "node:test";
import assert from "node:assert/strict";
import { isDefaultOverview, resetLabel, resetOverview } from "../src/lib/overviewreset.ts";
import { NO_FILTER } from "../src/lib/overviewfilter.ts";

test("unsorted and unfiltered is the default", () => {
  assert.equal(isDefaultOverview({ sort: null, filter: NO_FILTER }), true);
  assert.equal(isDefaultOverview({ sort: { key: "empty", direction: "asc" }, filter: NO_FILTER }), false);
  assert.equal(isDefaultOverview({ sort: null, filter: { emptyOnly: true, numericOnly: false } }), false);
});

test("reset drops both the sort and the chips", () => {
  const view = resetOverview();
  assert.deepEqual(view, { sort: null, filter: NO_FILTER });
  assert.equal(isDefaultOverview(view), true);
  assert.equal(resetLabel({ sort: null, filter: NO_FILTER }), "默认顺序");
  assert.equal(resetLabel({ sort: { key: "name", direction: "desc" }, filter: NO_FILTER }), "恢复默认顺序");
});
