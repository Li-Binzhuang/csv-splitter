// How long a notice stays, and what must never fade on its own.
import test from "node:test";
import assert from "node:assert/strict";
import { NOTICE_FADE_MS, noticeLife, stillCurrent } from "../src/lib/noticetime.ts";

test("a plain success fades, an error does not", () => {
  assert.equal(noticeLife({ hasUndo: false, isError: false, busy: false }).autoDismissMs, NOTICE_FADE_MS);
  assert.equal(noticeLife({ hasUndo: false, isError: true, busy: false }).autoDismissMs, null);
});

test("a notice carrying undo waits for the user", () => {
  assert.equal(noticeLife({ hasUndo: true, isError: false, busy: false }).autoDismissMs, null);
  assert.equal(noticeLife({ hasUndo: true, isError: false, busy: false }).closable, true);
});

test("progress text does not fade while the work runs", () => {
  assert.equal(noticeLife({ hasUndo: false, isError: false, busy: true }).autoDismissMs, null);
});

test("every notice can be closed by hand", () => {
  for (const facts of [
    { hasUndo: false, isError: false, busy: false },
    { hasUndo: false, isError: true, busy: false },
    { hasUndo: true, isError: false, busy: false },
  ]) {
    assert.equal(noticeLife(facts).closable, true);
  }
});

test("a stale timer cannot clear a newer notice", () => {
  assert.equal(stillCurrent("已复制", "已复制"), true);
  assert.equal(stillCurrent("已复制", "已删除第 3 行"), false);
  assert.equal(stillCurrent("", ""), false);
});

// A failure sentence explains why a job stopped; four seconds is not enough to read it, so a
// sticky notice must not start the countdown (the error/busy/undo cases already behave so).
test("a sticky notice waits for the reader", async () => {
  const { noticeLife } = await import("../src/lib/noticetime.ts");
  // isError is what the component sets for a sticky failure; the default still fades.
  assert.equal(noticeLife({ hasUndo: false, isError: true, busy: false }).autoDismissMs, null);
  assert.notEqual(noticeLife({ hasUndo: false, isError: false, busy: false }).autoDismissMs, null);
});
