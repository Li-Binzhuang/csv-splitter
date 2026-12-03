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

test("opening a floating drawer pulls focus in; docked or already-inside does not", async () => {
  const { focusOnOpen, restoreOnClose } = await import("../src/lib/focustrap.ts");
  assert.equal(focusOnOpen(true, false), true);
  assert.equal(focusOnOpen(true, true), false, "焦点已在抽屉里就别再抢");
  assert.equal(focusOnOpen(false, false), false, "并排抽屉不抢焦点");
  assert.equal(restoreOnClose(true), true);
  assert.equal(restoreOnClose(false), false);
});

test("opening lands on the panel, not on its corner 关闭 button", async () => {
  const { preferredFocusIndex } = await import("../src/lib/focustrap.ts");
  // Header close first, then the panel's own controls: skip the close button.
  assert.equal(
    preferredFocusIndex([{ header: true }, { header: false }, { header: false }]),
    1,
  );
  // No header at all: the first control is the panel's own.
  assert.equal(preferredFocusIndex([{ header: false }]), 0);
  // A panel with nothing focusable of its own still lands on close, not outside.
  assert.equal(preferredFocusIndex([{ header: true }]), 0);
  // Nothing to focus at all: nobody steals focus.
  assert.equal(preferredFocusIndex([]), -1);
});

test("the panel body wins over the header's close button", async () => {
  const { focusTargetScope } = await import("../src/lib/focustrap.ts");
  assert.equal(focusTargetScope(true), "content", "内容区有可聚焦控件就用它");
  assert.equal(focusTargetScope(false), "drawer", "否则退回整个抽屉");
});
