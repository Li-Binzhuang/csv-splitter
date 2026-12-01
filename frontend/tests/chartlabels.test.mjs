// Chart value labels: non-zero count and compact formatting.
import test from "node:test";
import assert from "node:assert/strict";
import { formatLabel, labelCount } from "../src/lib/chartlabels.ts";

test("labels only for non-zero bars", () => {
  assert.equal(labelCount([3, 0, null, 5, undefined]), 2);
  assert.equal(labelCount([0, 0]), 0);
  assert.equal(formatLabel(12), "12");
  assert.equal(formatLabel(12.5), "12.50");
  assert.equal(formatLabel(12_000), "12.0k");
  assert.equal(formatLabel(1_200_000), "1.2M");
});
