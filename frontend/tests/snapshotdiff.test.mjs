// Snapshot comparison: |A △ B| is exactly the rows one side holds and the other
// does not; duplicates count, and a reloaded pair parses back to the same diff.
import test from "node:test";
import assert from "node:assert/strict";
import {
  SNAPSHOT_SAMPLE,
  clearPair,
  diffHeadline,
  diffRows,
  diffSnapshots,
  fingerprint,
  pairFor,
  parseSnapshots,
  putSide,
  rowPreview,
  sameSnapshot,
  snapshotLabel,
  swapPair,
} from "../src/lib/snapshotdiff.ts";

const side = (rowsList, where = "", order = "") => ({
  where,
  order,
  rows: rowsList,
  total: rowsList.length,
  at: "2026-12-01T00:00:00.000Z",
});

test("the difference is the symmetric difference, counted by multiplicity", () => {
  const a = side(["r1", "r2", "r3", "r3"]);
  const b = side(["r3", "r4", "r4"]);
  const diff = diffSnapshots(a, b);
  assert.deepEqual(diff.onlyA, ["r1", "r2", "r3"]);
  assert.deepEqual(diff.onlyB, ["r4", "r4"]);
  assert.equal(diff.common, 1, "one shared r3");
  assert.equal(diff.symmetric, 5);
  assert.equal(diff.symmetric, diff.onlyA.length + diff.onlyB.length);
  assert.equal(diff.union, 4);
});

test("identical snapshots have no difference at all", () => {
  const rowsList = ["a", "b", "c"];
  const diff = diffSnapshots(side(rowsList), side([...rowsList]));
  assert.deepEqual(diff.onlyA, []);
  assert.deepEqual(diff.onlyB, []);
  assert.equal(diff.symmetric, 0);
  assert.equal(sameSnapshot(side(rowsList), side([...rowsList])), true);
});

test("disjoint snapshots differ by both full lengths", () => {
  const diff = diffSnapshots(side(["a", "b"]), side(["c", "d", "e"]));
  assert.equal(diff.common, 0);
  assert.equal(diff.symmetric, 5);
  assert.equal(diff.union, 5);
});

test("the same rows in a different order are not a difference", () => {
  const diff = diffSnapshots(side(["a", "b", "c"]), side(["c", "a", "b"]));
  assert.equal(diff.symmetric, 0);
  assert.equal(sameSnapshot(side(["a", "b", "c"]), side(["c", "a", "b"])), false, "order still differs");
});

test("the headline names both sides and the difference", () => {
  const a = side(["a", "b", "c"]);
  const b = side(["b", "c", "d"]);
  const text = diffHeadline(a, b, diffSnapshots(a, b));
  assert.match(text, /A 3 行/);
  assert.match(text, /共同 2/);
  assert.match(text, /差异 2/);
});

test("the list shows at most the requested rows, A before B", () => {
  const diff = diffSnapshots(side(["a1", "a2", "a3"]), side(["b1", "b2"]));
  const listed = diffRows(diff, 3);
  assert.deepEqual(
    listed.map((entry) => `${entry.side}:${entry.row}`),
    ["a:a1", "a:a2", "a:a3"],
  );
  assert.equal(diffRows(diff, 10).length, 5);
});

test("rows read back as cells and long cells are trimmed", () => {
  assert.equal(fingerprint(["1", "Paris", "10.50"]), "1\u0001Paris\u000110.50");
  assert.equal(rowPreview(fingerprint(["1", "Paris", "10.50"])), "1 · Paris · 10.50");
  const long = rowPreview(fingerprint(["x".repeat(200)]), 4, 40);
  assert.ok(long.length <= 40);
  assert.ok(long.endsWith("…"));
});

test("labels describe the filter in words, never as syntax", () => {
  assert.equal(snapshotLabel(null), "（未保存）");
  const label = snapshotLabel(side(["a"], "city=Puebla", ""));
  assert.match(label, /已筛选/);
  assert.match(label, /原始顺序/);
  assert.ok(!label.includes("city=Puebla"), "no raw clause in the label");
});

test("the two slots are independent per sheet and can swap and clear", () => {
  let store = putSide({}, "big.csv", "a", side(["a1"]));
  store = putSide(store, "big.csv", "b", side(["b1"]));
  store = putSide(store, "orders.csv", "a", side(["o1"]));
  assert.deepEqual(pairFor(store, "big.csv").a.rows, ["a1"]);
  assert.deepEqual(pairFor(store, "orders.csv").b, null);
  store = swapPair(store, "big.csv");
  assert.deepEqual(pairFor(store, "big.csv").a.rows, ["b1"]);
  store = clearPair(store, "big.csv");
  assert.deepEqual(pairFor(store, "big.csv"), { a: null, b: null });
  assert.deepEqual(pairFor(store, "orders.csv").a.rows, ["o1"]);
});

test("stored snapshots parse defensively and keep both slots", () => {
  assert.deepEqual(parseSnapshots(null), {});
  assert.deepEqual(parseSnapshots("not json"), {});
  assert.deepEqual(parseSnapshots("[]"), {});
  const stored = JSON.stringify({
    "big.csv": {
      a: { where: "", order: "", rows: ["x"], total: 10, at: "t" },
      b: { where: "city=Puebla", order: "", rows: ["y", "z"], total: 2, at: "t" },
    },
    "bad.csv": "nope",
  });
  const parsed = parseSnapshots(stored);
  assert.deepEqual(Object.keys(parsed), ["big.csv"]);
  assert.equal(parsed["big.csv"].b.rows.length, 2);
  assert.equal(parsed["big.csv"].a.total, 10);
  assert.equal(SNAPSHOT_SAMPLE >= 100, true);
});

test("a random fuzz keeps |A △ B| equal to onlyA + onlyB", () => {
  let seed = 7;
  const next = () => {
    seed = (seed * 1103515245 + 12345) % 2 ** 31;
    return seed / 2 ** 31;
  };
  for (let round = 0; round < 50; round += 1) {
    const make = () => Array.from({ length: Math.floor(next() * 12) }, () => `r${Math.floor(next() * 8)}`);
    const a = side(make());
    const b = side(make());
    const diff = diffSnapshots(a, b);
    assert.equal(diff.symmetric, diff.onlyA.length + diff.onlyB.length);
    // Multiset identity: |A| + |B| = 2·common + symmetric.
    assert.equal(diff.common * 2 + diff.symmetric, a.rows.length + b.rows.length);
    assert.ok(diff.union <= a.rows.length + b.rows.length);
  }
});
