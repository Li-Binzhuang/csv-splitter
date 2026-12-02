// Every destructive click says what it destroys and what can be recovered.
import test from "node:test";
import assert from "node:assert/strict";
import { dangerPrompt, dangerUndoable } from "../src/lib/danger.ts";

test("each action names its subject", () => {
  assert.match(dangerPrompt("delete-row", 12, { cols: 7 }).question, /第 12 行/);
  assert.match(dangerPrompt("delete-row", 12, { cols: 7 }).question, /7 列/);
  assert.match(dangerPrompt("clear-rules", 3).question, /3 条/);
  assert.match(dangerPrompt("delete-view", "只看 Puebla").question, /只看 Puebla/);
});

test("the recovery note tells the truth about what comes back", () => {
  assert.match(dangerPrompt("delete-row", 1, { cols: 2 }).recovery, /撤销/);
  assert.match(dangerPrompt("clear-notes", 4).recovery, /找不回来/);
  assert.match(dangerPrompt("clear-rules", 2).recovery, /数据不动/);
  assert.equal(dangerUndoable("delete-row"), true);
  assert.equal(dangerUndoable("clear-notes"), false);
});

test("confirm buttons are never just 确定", () => {
  for (const action of ["delete-row", "clear-rules", "clear-notes", "delete-view"]) {
    const prompt = dangerPrompt(action, 1, { cols: 1 });
    assert.match(prompt.confirm, /^确认/, action);
    assert.ok(prompt.confirm.length > 2, action);
  }
});
