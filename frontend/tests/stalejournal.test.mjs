import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  discardArmedTitle,
  discardLabel,
  staleJournalSentence,
  staleJournalChoices,
} from "../src/lib/stalejournal.ts";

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

// 12-17 夜：丢弃不可撤销，而它和「仍然应用」并排——一次误点就把编辑全没了。
test("丢弃按钮先说「不可撤销」，第二节才真的删", () => {
  const idle = discardLabel(false);
  const armed = discardLabel(true);
  assert.match(idle, /丢弃这条编辑记录/, "按钮得先说清自己要做什么");
  assert.match(idle, /不可撤销/, "不可撤销不写在按钮上，用户点下去才知道");
  assert.notEqual(idle, armed, "第二次点击前按钮必须换个样子，否则看不出自己已经进入确认步");
  assert.match(armed, /真的丢弃/, "第二节要把「这次真的删」说在按钮上");
  const title = discardArmedTitle();
  assert.match(title, /再点一次/, "提示里要说清还差一下");
  assert.match(title, /导出/, "退路（先导出）要在提示里，而不是让用户自己想");
});

test("横幅的丢弃是两次点击：第一次只改按钮，不改磁盘", () => {
  const table = readFileSync(new URL("../src/components/DataTable.tsx", import.meta.url), "utf8");
  const block = table.slice(table.indexOf('className={discardArmed ? "danger link-button"'));
  const handler = block.slice(0, block.indexOf("title={discardArmed"));
  // 括号要转义：`(true)` 在正则里是捕获组，不是字面量。
  assert.ok(/if \(!discardArmed\) {\s*setDiscardArmed\(true\);\s*return;/.test(handler), "第一次点击必须提前返回，否则确认步只是装饰");
  const firstReturn = handler.indexOf("return;");
  const discarding = handler.indexOf("discardJournal(path)");
  assert.ok(discarding > firstReturn, "discardJournal 必须在「未确认」分支之后才可能出现");
  assert.ok(table.includes("setDiscardArmed(false);\n              setStaleJournal(null);"), "收起横幅（仍然应用）时必须把确认状态一起清掉");
});
