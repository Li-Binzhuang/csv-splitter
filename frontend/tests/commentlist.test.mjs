// Comment panel data: flatten A1 notes, sort by position, text/address filter.
import test from "node:test";
import assert from "node:assert/strict";
import { commentEntries, filterComments } from "../src/lib/commentlist.ts";

test("notes flatten to positions in row-major order", () => {
  const entries = commentEntries(
    { "orders.csv": { A2: "first", C5: "third", B3: "second", "": "" } },
    "orders.csv",
  );
  assert.deepEqual(entries.map((e) => e.address), ["A2", "B3", "C5"]);
  assert.deepEqual(entries.map((e) => [e.row, e.col]), [[0, 0], [1, 1], [3, 2]]);
  assert.deepEqual(commentEntries({}, "x.csv"), []);
});

test("filter matches text or address, case-insensitively", () => {
  const entries = commentEntries(
    { "o.csv": { A2: "金额异常", C5: "city typo", B3: "second" } },
    "o.csv",
  );
  assert.equal(filterComments(entries, "金额").length, 1);
  assert.equal(filterComments(entries, "TYPO").length, 1);
  assert.equal(filterComments(entries, "b3").length, 1);
  assert.equal(filterComments(entries, "").length, 3);
});
