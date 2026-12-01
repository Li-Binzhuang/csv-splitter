// Resize hints: column/row text and count.
import test from "node:test";
import assert from "node:assert/strict";
import { heightHint, resizeHintCount, widthHint } from "../src/lib/resizehint.ts";

test("resize hint names the column and pixels", () => {
  assert.equal(widthHint("city", 120.4), "city · 120px");
  assert.equal(heightHint(24.6), "行高 · 25px");
  assert.equal(resizeHintCount([widthHint("a", 80), heightHint(20)]), 2);
});
