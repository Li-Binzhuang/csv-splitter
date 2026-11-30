// Dictionary CSV: one row per column, escaping and filename.
import test from "node:test";
import assert from "node:assert/strict";
import { buildDictionaryCsv, dictCsvName } from "../src/lib/dictcsv.ts";

test("dictionary csv has a header plus one row per column", () => {
  const entries = [
    { name: "city", kind: "text", empty: 0, distinct: 8, sampled: 10, tops: ["A", "B"] },
    { name: "note", kind: "text", empty: 2, distinct: 2, sampled: 10, tops: ['x, "y"'] },
  ];
  const csv = buildDictionaryCsv(entries);
  const lines = csv.split("\r\n");
  assert.equal(lines.length, 3);
  assert.equal(lines[0], "列,类型,空值,去重,采样,常见值,说明");
  assert.equal(lines[1], "city,text,0,8,10,A / B,");
  assert.match(lines[2], /note,text,2,2,10,"x, ""y""",/);
  assert.equal(dictCsvName("data/orders.csv"), "orders-dictionary.csv");
});
