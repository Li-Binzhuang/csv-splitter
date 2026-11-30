// Empty-share copy: percent maths, text and label.
import test from "node:test";
import assert from "node:assert/strict";
import { emptyColumns, emptyColumnsCopyLabel, emptyColumnsCopyText, emptyCopyLabel, emptyCopyText, emptyShare, nonEmptyColumns, nonEmptyCopyLabel, nonEmptyCopyText, shareText } from "../src/lib/emptycopy.ts";

const row = { name: "city", kind: "text", empty: 12, distinct: 4, sampled: 5000, top: [] };

test("the share is a percentage of the sampled rows", () => {
  assert.equal(emptyShare(12, 5000), 0.24);
  assert.equal(shareText(12, 5000), "0.24%");
  assert.equal(emptyShare(0, 5000), 0);
  assert.equal(emptyShare(5, 0), null);
  assert.equal(shareText(5, 0), "—");
});

test("copy text carries column, count and share", () => {
  assert.equal(emptyCopyText(row, 5000), "city\t12\t0.24%");
  assert.equal(emptyCopyLabel(row), "复制空值（12）");
});

test("columns without empties list and copy in sheet order", () => {
  const rows = [
    { name: "id", kind: "number", empty: 0, distinct: 5, sampled: 5, top: [] },
    { name: "note", kind: "text", empty: 9, distinct: 2, sampled: 5, top: [] },
    { name: "city", kind: "text", empty: 0, distinct: 3, sampled: 5, top: [] },
  ];
  assert.deepEqual(nonEmptyColumns(rows), ["id", "city"]);
  assert.equal(nonEmptyCopyText(rows), "id, city");
  assert.equal(nonEmptyCopyLabel(rows), "复制非空列清单（2）");
});

test("columns with empties copy as name<TAB>count lines", () => {
  const rows = [
    { name: "id", kind: "number", empty: 0, distinct: 5, sampled: 5, top: [] },
    { name: "note", kind: "text", empty: 9, distinct: 2, sampled: 5, top: [] },
    { name: "city", kind: "text", empty: 2, distinct: 3, sampled: 5, top: [] },
  ];
  assert.deepEqual(emptyColumns(rows), [{ name: "note", empty: 9 }, { name: "city", empty: 2 }]);
  assert.equal(emptyColumnsCopyText(rows), "note\t9\ncity\t2");
  assert.equal(emptyColumnsCopyLabel(rows), "复制空值列清单（2）");
});
