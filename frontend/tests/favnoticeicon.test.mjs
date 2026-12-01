// Notice icons for success and failure.
import test from "node:test";
import assert from "node:assert/strict";
import { errorIcon, iconCount, successIcon } from "../src/lib/favnoticeicon.ts";

test("notices carry distinct icons", () => {
  assert.equal(successIcon(), "✓");
  assert.equal(errorIcon(), "⚠");
  assert.equal(iconCount(), 2);
});
