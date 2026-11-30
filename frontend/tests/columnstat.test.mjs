// Column stat lines: counts, numeric aggregates and uniqueness hints.
import test from "node:test";
import assert from "node:assert/strict";
import {
  countLines,
  emptyRateCopyLabel,
  emptyRateCopyText,
  uniqueCopyLabel,
  uniqueCopyText,
  uniquenessHint,
  uniqueShare,
} from "../src/lib/columnstat.ts";

test("counts are formatted and numeric columns add a second line", () => {
  const rows = countLines({
    name: "amount",
    unique: 5000,
    empty: 0,
    sampled: 5000,
    numeric: { count: 5000, sum: 2_500_000, mean: 500 },
  });
  assert.equal(rows.length, 2);
  assert.match(rows[0], /空值 0 · 唯一 5,000 · 样本 5,000 行/);
  assert.match(rows[1], /和 2.50M · 均值 500/);
});

test("text columns produce a single line", () => {
  const rows = countLines({ name: "city", unique: 4, empty: 0, sampled: 5000 });
  assert.equal(rows.length, 1);
});

test("uniqueness hints only fire at the extremes", () => {
  assert.equal(uniqueShare({ name: "id", unique: 5000, empty: 0, sampled: 5000 }), 1);
  assert.equal(uniquenessHint({ name: "id", unique: 5000, empty: 0, sampled: 5000 }), "id 几乎每行唯一");
  assert.equal(uniquenessHint({ name: "city", unique: 4, empty: 0, sampled: 5000 }), "city 取值很少（适合当分组键）");
  assert.equal(uniquenessHint({ name: "note", unique: 900, empty: 0, sampled: 5000 }), "");
});

test("the unique count copies as column<TAB>distinct<TAB>sampled", () => {
  const fact = { name: "city", unique: 8, empty: 0, sampled: 5000 };
  assert.equal(uniqueCopyText(fact), "city\t8\t5000");
  assert.equal(uniqueCopyLabel(fact), "复制唯一值数（8）");
  assert.equal(uniqueCopyLabel(null), "复制唯一值数");
});

test("empty-rate copy carries counts and share", () => {
  const fact = { name: "note", unique: 900, empty: 2, sampled: 5000 };
  assert.equal(emptyRateCopyText(fact), "note\t2\t5000\t0.04%");
  assert.equal(emptyRateCopyLabel(fact), "复制空值率（0.04%）");
});
