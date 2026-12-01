// Recent-activity log: what the user just did, in their words.
import test from "node:test";
import assert from "node:assert/strict";
import { record, describe, summary, load, save, ACTIVITY_KEY } from "../src/lib/activitylog.ts";

const at = (minute) => new Date(2026, 11, 1, 18, minute).getTime();

test("the newest entry comes first", () => {
  const list = record([], { kind: "filter", detail: "筛选 city=CDMX", at: at(1) });
  const next = record(list, { kind: "export", detail: "导出 CSV · 72 行", at: at(2) });
  assert.deepEqual(next.map((e) => e.kind), ["export", "filter"]);
});

test("the list stays capped", () => {
  let list = [];
  for (let i = 0; i < 30; i += 1) {
    list = record(list, { kind: "sort", detail: `排序 amount 第 ${i} 次`, at: at(i) }, 5);
  }
  assert.equal(list.length, 5);
  assert.match(list[0].detail, /第 29 次/);
});

test("repeating the same action refreshes it instead of stacking", () => {
  const first = record([], { kind: "sort", detail: "按 amount 降序", at: at(1) });
  const again = record(first, { kind: "sort", detail: "按 amount 降序", at: at(5) });
  assert.equal(again.length, 1);
  assert.equal(again[0].at, at(5));
});

test("a line reads as time plus what happened", () => {
  assert.equal(describe({ kind: "export", detail: "导出 CSV · 49,848 行", at: at(7) }), "18:07 导出 CSV · 49,848 行");
});

test("the summary shows the newest few lines", () => {
  const list = [
    { kind: "export", detail: "导出 CSV", at: at(3) },
    { kind: "filter", detail: "筛选 city=CDMX", at: at(2) },
    { kind: "sort", detail: "排序 amount", at: at(1) },
  ];
  const text = summary(list, 2);
  assert.equal(text.split("\n").length, 2);
  assert.match(text, /导出 CSV/);
  assert.doesNotMatch(text, /排序 amount/);
});

test("saving and loading round-trips, bad payloads are ignored", () => {
  const store = new Map();
  const storage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v) };
  save([{ kind: "open", detail: "打开 t.csv", at: at(1) }], storage);
  assert.ok(store.get(ACTIVITY_KEY));
  assert.equal(load(storage).length, 1);

  store.set(ACTIVITY_KEY, "not json");
  assert.deepEqual(load(storage), []);
  store.set(ACTIVITY_KEY, JSON.stringify([{ kind: "nope", detail: "x", at: 1 }]));
  assert.deepEqual(load(storage), []);
});

test("an export keeps the request that produced it", () => {
  const first = record([], {
    kind: "export",
    detail: "导出 CSV · 200 行",
    at: at(1),
    url: "http://serve/export?path=t.csv",
  });
  assert.equal(first[0].url, "http://serve/export?path=t.csv");

  // Repeating the same export refreshes the line and the url, without stacking.
  const again = record(first, {
    kind: "export",
    detail: "导出 CSV · 200 行",
    at: at(9),
    url: "http://serve/export?path=t.csv&where=city%3DCDMX",
  });
  assert.equal(again.length, 1);
  assert.equal(again[0].at, at(9));
  assert.match(again[0].url ?? "", /where=city/);

  // The summary stays a sentence; the url is not dumped into it.
  assert.doesNotMatch(summary(again, 1), /http/);
});

test("clearing the history needs a second click", async () => {
  const { clearPrompt, clearArmed, CLEAR_CONFIRM_MS } = await import("../src/lib/activitylog.ts");
  assert.match(clearPrompt(3), /将删除最近 3 条/);
  assert.match(clearPrompt(0), /已经是空的/);
  assert.equal(clearArmed(null, 1000), false);
  assert.equal(clearArmed(1000, 1000 + CLEAR_CONFIRM_MS - 1), true);
  assert.equal(clearArmed(1000, 1000 + CLEAR_CONFIRM_MS), false);
});
