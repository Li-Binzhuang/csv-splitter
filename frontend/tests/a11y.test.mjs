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

test("a column header says what it does", async () => {
  const { headerHint } = await import("../src/lib/a11y.ts");
  assert.equal(headerHint("amount", "数字列"), "amount（数字列） · 点一下排序，拖动可调列顺序");
  // No kind available (schema not loaded yet): the name and the gestures still suffice.
  assert.equal(headerHint("city"), "city · 点一下排序，拖动可调列顺序");
  // The old text showed the raw kind and never mentioned sorting.
  assert.ok(!headerHint("amount", "数字列").includes("drag to reorder"));
});
