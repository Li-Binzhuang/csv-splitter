// Note replies: each reply is one more line of the same cell thread, counts match
// what was saved, and an emptied thread leaves no key behind.
import test from "node:test";
import assert from "node:assert/strict";
import {
  REPLY_MAX,
  addReply,
  cleanReply,
  clearThread,
  loadReplies,
  parseReplyStore,
  removeReply,
  repliesFor,
  replyCount,
  replyCountLabel,
  replyTimeLabel,
  saveReplies,
  sheetReplyCount,
  withThread,
} from "../src/lib/replies.ts";

const at = (n) => `2026-12-01T11:0${n}:00.000Z`;

// Acceptance for area EZ: reply count === replies saved on that thread.
test("the reply count equals what the thread holds", () => {
  let store = {};
  for (const n of ["第一条", "第二条", "第三条"]) store = addReply(store, "orders.csv", "B3", n, at(1));
  assert.equal(replyCount(store, "orders.csv", "B3"), 3);
  assert.equal(repliesFor(store, "orders.csv", "B3").length, 3);
  assert.equal(replyCount(store, "orders.csv", "C3"), 0, "another cell has its own thread");
  assert.equal(replyCount(store, "big.csv", "B3"), 0, "another sheet has its own thread");
});

test("an empty reply is refused and leaves the store untouched", () => {
  const store = addReply({}, "orders.csv", "B3", "有内容", at(1));
  assert.equal(addReply(store, "orders.csv", "B3", "   "), store);
  assert.equal(addReply(store, "orders.csv", "B3", ""), store);
  assert.equal(replyCount(store, "orders.csv", "B3"), 1);
});

test("replies are trimmed and capped", () => {
  assert.equal(cleanReply("  hi  "), "hi");
  assert.equal(cleanReply("x".repeat(REPLY_MAX + 20)).length, REPLY_MAX);
  const store = addReply({}, "orders.csv", "B3", `  ${"y".repeat(REPLY_MAX + 5)}  `, at(1));
  assert.equal(repliesFor(store, "orders.csv", "B3")[0].text.length, REPLY_MAX);
});

test("deleting one reply keeps the order of the rest", () => {
  let store = addReply({}, "orders.csv", "B3", "a", at(1));
  store = addReply(store, "orders.csv", "B3", "b", at(2));
  store = addReply(store, "orders.csv", "B3", "c", at(3));
  store = removeReply(store, "orders.csv", "B3", 1);
  assert.deepEqual(
    repliesFor(store, "orders.csv", "B3").map((entry) => entry.text),
    ["a", "c"],
  );
  assert.equal(removeReply(store, "orders.csv", "B3", 9), store, "out-of-range index is a no-op");
  assert.equal(removeReply(store, "orders.csv", "no-such-cell", 0), store);
});

test("the last reply removed leaves no key, and clearThread drops the thread", () => {
  let store = addReply({}, "orders.csv", "B3", "only", at(1));
  store = removeReply(store, "orders.csv", "B3", 0);
  assert.deepEqual(Object.keys(store), []);
  assert.deepEqual(repliesFor(store, "orders.csv", "B3"), []);

  const cleared = clearThread(addReply({}, "orders.csv", "B3", "x", at(1)), "orders.csv", "B3");
  assert.deepEqual(repliesFor(cleared, "orders.csv", "B3"), []);
  assert.deepEqual(withThread({}, "orders.csv", "B3", []), {}, "an empty sheet leaves no path key");
});

test("sheet totals and labels read in words", () => {
  let store = addReply({}, "orders.csv", "B3", "a", at(1));
  store = addReply(store, "orders.csv", "C4", "b", at(2));
  store = addReply(store, "orders.csv", "C4", "c", at(3));
  assert.equal(sheetReplyCount(store, "orders.csv"), 3);
  assert.equal(replyCountLabel(0), "还没有回复");
  assert.equal(replyCountLabel(3), "3 条回复");
  assert.equal(replyTimeLabel(""), "");
  assert.equal(replyTimeLabel("not a date"), "not a date");
  assert.match(replyTimeLabel(at(1)), /^2026-12-01 \d{2}:\d{2}$/);
});

test("stored threads parse defensively", () => {
  assert.deepEqual(parseReplyStore(null), {});
  assert.deepEqual(parseReplyStore("not json"), {});
  assert.deepEqual(parseReplyStore("[]"), {});
  const parsed = parseReplyStore(
    JSON.stringify({
      "orders.csv": {
        B3: [{ text: "ok", at: "t" }, { text: "   ", at: "t" }, { text: 5 }],
        C4: [],
      },
      "bad.csv": 7,
    }),
  );
  assert.deepEqual(Object.keys(parsed), ["orders.csv"]);
  assert.deepEqual(parsed["orders.csv"].B3, [{ text: "ok", at: "t" }]);
  assert.equal(parsed["orders.csv"].C4, undefined, "empty threads are dropped");
});

test("a thread round-trips through storage", () => {
  const store = addReply({}, "orders.csv", "B3", "结论：按季度汇总", at(9));
  const back = parseReplyStore(JSON.stringify(store));
  assert.deepEqual(back, store);
  // The public load/save pair degrades to empty without a localStorage.
  assert.deepEqual(loadReplies(), {});
  saveReplies(store);
});
