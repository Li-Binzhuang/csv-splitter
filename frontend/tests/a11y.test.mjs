// Funnel accessibility: one labelled control per column.
import test from "node:test";
import assert from "node:assert/strict";
import { funnelA11yCount, funnelLabel, keyboardHint } from "../src/lib/a11y.ts";

test("every column funnel is labelled", () => {
  assert.equal(funnelLabel("city"), "筛选 city");
  assert.equal(funnelA11yCount(["id", "city", "amount"]), 3);
  assert.equal(funnelA11yCount([]), 0);
  assert.match(keyboardHint(), /Enter/);
});
