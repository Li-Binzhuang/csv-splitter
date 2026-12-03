// Shift+wheel is the only way a plain mouse can scroll sideways; the grid must honour it.
import test from "node:test";
import assert from "node:assert/strict";
import { wheelIntent, wheelIsHorizontal } from "../src/lib/wheel.ts";

test("shift turns a vertical wheel into horizontal motion", () => {
  const intent = wheelIntent({ deltaX: 0, deltaY: 120, shiftKey: true });
  assert.deepEqual(intent, { x: 120, y: 0 });
  assert.equal(wheelIsHorizontal(intent), true);
});

test("a trackpad's own horizontal delta is left alone, shift or not", () => {
  assert.deepEqual(wheelIntent({ deltaX: 80, deltaY: 0, shiftKey: false }), { x: 80, y: 0 });
  assert.deepEqual(wheelIntent({ deltaX: 80, deltaY: 4, shiftKey: true }), { x: 80, y: 4 });
});

test("without shift a vertical wheel stays vertical", () => {
  const intent = wheelIntent({ deltaX: 0, deltaY: -240, shiftKey: false });
  assert.deepEqual(intent, { x: 0, y: -240 });
  assert.equal(wheelIsHorizontal(intent), false);
});

test("missing numbers do not become NaN", () => {
  assert.deepEqual(wheelIntent({ deltaX: Number.NaN, deltaY: 40, shiftKey: true }), { x: 40, y: 0 });
});
