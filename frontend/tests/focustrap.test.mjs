// While the drawer floats, Tab must stay inside it.
import test from "node:test";
import assert from "node:assert/strict";
import { trapNext } from "../src/lib/focustrap.ts";

const base = { overlay: true, count: 5, index: 0, backwards: false };

test("tabbing off the last control wraps to the first", () => {
  assert.equal(trapNext({ ...base, index: 4 }), 0);
});

test("shift-tabbing off the first wraps to the last", () => {
  assert.equal(trapNext({ ...base, index: 0, backwards: true }), 4);
});

test("in the middle the browser keeps its own order", () => {
  assert.equal(trapNext({ ...base, index: 2 }), null);
});

test("focus that escaped is pulled back in, at the right end", () => {
  assert.equal(trapNext({ ...base, index: -1 }), 0);
  assert.equal(trapNext({ ...base, index: -1, backwards: true }), 4);
});

test("a docked drawer traps nothing, and an empty one cannot", () => {
  assert.equal(trapNext({ ...base, overlay: false, index: 4 }), null);
  assert.equal(trapNext({ ...base, count: 0, index: -1 }), null);
});
