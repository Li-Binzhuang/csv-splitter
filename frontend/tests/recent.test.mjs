// Recent-file list: de-duplicate by path, newest first, capped, and tolerant of
// garbage in localStorage.
import test from "node:test";
import assert from "node:assert/strict";
import { RECENT_MAX, parseRecent, pushRecent } from "../src/lib/recent.ts";

test("new entries go to the front and duplicates collapse", () => {
  let list = pushRecent([], { path: "a.csv", dir: "." });
  list = pushRecent(list, { path: "b.csv", dir: "sub" });
  assert.deepEqual(list.map((e) => e.path), ["b.csv", "a.csv"]);
  list = pushRecent(list, { path: "a.csv", dir: "." });
  assert.deepEqual(list.map((e) => e.path), ["a.csv", "b.csv"], "re-opening moves it up");
  assert.equal(list.length, 2);
});

test("the list is capped at RECENT_MAX", () => {
  let list = [];
  for (let i = 0; i < 8; i += 1) list = pushRecent(list, { path: `f${i}.csv`, dir: "." });
  assert.equal(list.length, RECENT_MAX);
  assert.equal(list[0].path, "f7.csv");
  assert.equal(list.at(-1).path, "f3.csv");
});

test("parsing rejects garbage instead of throwing", () => {
  assert.deepEqual(parseRecent(null), []);
  assert.deepEqual(parseRecent("not json"), []);
  assert.deepEqual(parseRecent("[1,2]"), []);
  assert.deepEqual(parseRecent(JSON.stringify([{ path: "a.csv", dir: "." }, { path: 5 }])), [
    { path: "a.csv", dir: "." },
  ]);
});

test("parsing also caps an oversized stored list", () => {
  const many = Array.from({ length: 9 }, (_, i) => ({ path: `f${i}.csv`, dir: "." }));
  assert.equal(parseRecent(JSON.stringify(many)).length, RECENT_MAX);
});
