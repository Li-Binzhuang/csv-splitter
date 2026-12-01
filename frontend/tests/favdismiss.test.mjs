// Error dismissal control.
import test from "node:test";
import assert from "node:assert/strict";
import { dismissClearsError, dismissLabel } from "../src/lib/favdismiss.ts";

test("error notice has a dismiss control", () => {
  assert.equal(dismissLabel(), "×");
  assert.equal(dismissClearsError(), 1);
});
