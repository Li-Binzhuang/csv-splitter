// Empty-rate copy: per-column line, aggregate text and label.
import test from "node:test";
import assert from "node:assert/strict";
import {
  emptyRateLine,
  emptyRatesLabel,
  emptyRatesText,
  uniqueRateLine,
  uniqueRatesLabel,
  uniqueRatesText,
} from "../src/lib/overviewrates.ts";

test("each line carries counts and a percentage", () => {
  const rows = [
    { name: "id", kind: "number", empty: 0, distinct: 5000, sampled: 5000, top: [] },
    { name: "note", kind: "text", empty: 2, distinct: 4000, sampled: 5000, top: [] },
  ];
  assert.equal(emptyRateLine(rows[0]), "id\t0\t5000\t0.00%");
  assert.equal(emptyRateLine(rows[1]), "note\t2\t5000\t0.04%");
  assert.equal(emptyRatesText(rows), "id\t0\t5000\t0.00%\nnote\t2\t5000\t0.04%");
  assert.equal(emptyRatesLabel(2), "复制空值率（2 列）");
});

test("unique-rate lines use distinct over sampled", () => {
  const rows = [
    { name: "id", kind: "number", empty: 0, distinct: 5000, sampled: 5000, top: [] },
    { name: "city", kind: "text", empty: 0, distinct: 8, sampled: 5000, top: [] },
  ];
  assert.equal(uniqueRateLine(rows[0]), "id\t5000\t5000\t100.00%");
  assert.equal(uniqueRateLine(rows[1]), "city\t8\t5000\t0.16%");
  assert.equal(uniqueRatesText(rows), "id\t5000\t5000\t100.00%\ncity\t8\t5000\t0.16%");
  assert.equal(uniqueRatesLabel(2), "复制唯一率（2 列）");
});
