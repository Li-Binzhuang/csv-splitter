// Worksheet protection: a UI lock that every mutation path consults.
import test from "node:test";
import assert from "node:assert/strict";
import {
  blockedNotice,
  canMutate,
  isLocked,
  lockLabel,
  toggleLock,
} from "../src/lib/protection.ts";

test("toggling a sheet flips its lock without touching others", () => {
  let state = toggleLock({}, "big.csv");
  assert.equal(isLocked(state, "big.csv"), true);
  assert.equal(isLocked(state, "orders.csv"), false);
  state = toggleLock(state, "big.csv");
  assert.equal(isLocked(state, "big.csv"), false);
  assert.deepEqual(state, {});
});

test("mutation is refused while locked", () => {
  assert.equal(canMutate(false), true);
  assert.equal(canMutate(true), false);
  // The composed guard the grid uses: an unlocked sheet must be editable, and a
  // locked one must refuse. Passing the wrong polarity here silently made every
  // edit require locking the sheet first.
  const editable = (state, path) => canMutate(isLocked(state, path));
  assert.equal(editable({}, "a.csv"), true, "unlocked sheet is editable");
  assert.equal(editable({ "a.csv": true }, "a.csv"), false, "locked sheet refuses");
  assert.equal(editable({ "b.csv": true }, "a.csv"), true, "another sheet's lock does not apply");
  assert.match(blockedNotice(), /locked/);
});
