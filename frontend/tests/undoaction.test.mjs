// A promise of undo in the confirm dialog must be kept in the notice bar.
import test from "node:test";
import assert from "node:assert/strict";
import { undoAvailable, undoNotice, undoOffer } from "../src/lib/undoaction.ts";

test("journal-backed changes offer a labelled undo", () => {
  assert.equal(undoOffer("delete-row").label, "撤销删除");
  assert.equal(undoAvailable("delete-row"), true);
  assert.equal(undoAvailable("paste"), true);
});

test("changes that are not journalled stay silent", () => {
  assert.equal(undoAvailable("rules"), false);
  assert.equal(undoAvailable("notes"), false);
  assert.equal(undoOffer("rules").label, "");
});

test("the notice names what comes back, not just the button", () => {
  const text = undoNotice("delete-row", "已删除第 3 行");
  assert.match(text, /已删除第 3 行/);
  assert.match(text, /撤销删除/);
  assert.match(text, /刚才删掉的那一行/);
});

test("when there is no undo the notice is just the fact", () => {
  assert.equal(undoNotice("rules", "已清除全部规则"), "已清除全部规则");
});
