import test from "node:test";
import assert from "node:assert/strict";
import { staleJournalSentence, staleJournalChoices } from "../src/lib/stalejournal.ts";

test("the banner shows the three facts a reader needs", () => {
  const line = staleJournalSentence({ operations: 3, journalMtime: 1797390000, baseMtime: 1797396000 });
  assert.match(line, /3 处编辑/);
  assert.match(line, /最后修改于/);
  assert.match(line, /当前文件改于/);
  assert.ok(!line.includes("**"), line);
});

test("unknown timestamps say so instead of printing 1970", () => {
  const line = staleJournalSentence({ operations: 1, journalMtime: 0, baseMtime: 0 });
  assert.match(line, /时间未知/);
  assert.match(line, /1 处编辑/);
});

test("both choices explain themselves", () => {
  const { keep, discard } = staleJournalChoices();
  assert.match(keep, /默认行为/);
  assert.match(discard, /不可撤销/);
});

test("timestamps carry seconds, so a few seconds of difference is visible", () => {
  const line = staleJournalSentence({ operations: 2, journalMtime: 1797390000, baseMtime: 1797390005 });
  assert.match(line, /\d{2}:\d{2}:\d{2}/);
  assert.notEqual(line.match(/最后修改于 ([^，]+)/)[1], line.match(/当前文件改于 ([^—]+)/)[1]);
});
