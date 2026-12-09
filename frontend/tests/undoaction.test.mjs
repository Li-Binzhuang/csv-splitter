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

// A replace writes one journal block, so one undo takes the whole batch back. The success
// message already said so; the button next to it has to exist for that to be true.
test("a replace offers one undo for the whole batch", async () => {
  const { undoAvailable, undoNotice, undoOffer } = await import("../src/lib/undoaction.ts");
  assert.equal(undoAvailable("replace"), true);
  assert.equal(undoOffer("replace").label, "撤销替换");
  const text = undoNotice("replace", "替换 2 处");
  assert.match(text, /替换 2 处/);
  assert.match(text, /撤销替换/);
  assert.match(text, /刚才替换掉的所有单元格/);
});

// Splitting a column is journalled like the other writes, so its notice offers the same
// one-click undo instead of a sentence the reader cannot act on.
test("a column split offers one undo for the whole operation", async () => {
  const { undoAvailable, undoOffer, undoNotice } = await import("../src/lib/undoaction.ts");
  assert.equal(undoAvailable("split"), true);
  assert.equal(undoOffer("split").label, "撤销分列");
  const text = undoNotice("split", "已分列：city 拆成 2 列");
  assert.match(text, /撤销分列/);
  assert.match(text, /刚才拆出来的列与值/);
});
