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
  assert.match(blockedNotice(), /locked/);
});
