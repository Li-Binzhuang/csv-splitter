// Reference-line badge count equals configured lines.
import test from "node:test";
import assert from "node:assert/strict";
import { refBadgeLabel, refLineCount, refLineSummary } from "../src/lib/chartrefs.ts";

test("reference badge counts configured lines", () => {
  assert.equal(refLineCount([100, 200]), 2);
  assert.equal(refLineCount(undefined), 0);
  assert.equal(refLineSummary([100, 200]), "2 条参考线");
  assert.equal(refLineSummary([]), "无参考线");
  assert.equal(refBadgeLabel([100, 200]), "参考线 2");
  assert.equal(refBadgeLabel([]), "");
});
