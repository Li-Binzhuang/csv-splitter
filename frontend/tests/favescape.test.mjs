// Escape maps to confirm or close depending on pending import.
import test from "node:test";
import assert from "node:assert/strict";
import { escapeAction, escapeHint } from "../src/lib/favescape.ts";

test("escape closes or confirms pending import", () => {
  assert.equal(escapeAction(0), "close");
  assert.equal(escapeAction(2), "confirm");
  assert.match(escapeHint(), /Esc/);
});
