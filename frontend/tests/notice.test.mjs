// The notice line: what restarts the timer, and what does not.
import test from "node:test";
import assert from "node:assert/strict";
import { NOTICE_MS, nextNoticeSeq, noticeStartsTimer } from "../src/lib/notice.ts";

test("a notice starts the countdown", () => {
  assert.equal(noticeStartsTimer("已复制"), true);
});

test("clearing the line does not start a countdown", () => {
  assert.equal(noticeStartsTimer(""), false);
});

test("showing the same text again still moves the sequence", () => {
  const first = nextNoticeSeq(0);
  const second = nextNoticeSeq(first);
  assert.notEqual(first, second, "identical text must still restart the timer");
  assert.equal(second, 2);
});

test("the countdown is long enough to read a sentence", () => {
  assert.ok(NOTICE_MS >= 3000 && NOTICE_MS <= 10000, String(NOTICE_MS));
});
