// Data dictionary: schema + sampled stats merge, filter, summary.
import test from "node:test";
import assert from "node:assert/strict";
import { dictionaryEntries, dictionarySummary, filterDictionary } from "../src/lib/dictionary.ts";

test("entries join by name and keep empty/distinct/tops", () => {
  const entries = dictionaryEntries(
    [{ name: "city", kind: "text" }, { name: "amount", kind: "number" }, { name: "note", kind: "text" }],
    [
      { name: "city", unique: 4, empty: 0, sampled: 10, top: [["Puebla", 3], ["CDMX", 2], ["Oaxaca", 1], ["X", 1]] },
      { name: "amount", unique: 8, empty: 0, sampled: 10, top: [["12", 1]] },
    ],
  );
  assert.equal(entries.length, 3);
  assert.equal(entries[0].distinct, 4);
  assert.deepEqual(entries[0].tops, ["Puebla", "CDMX", "Oaxaca"]);
  assert.equal(entries[2].empty, 0);
  assert.equal(entries[2].sampled, 0);
  assert.equal(dictionarySummary(entries), "3 列 · 0 列有空值");
});

test("filter matches name, kind or a top value", () => {
  const entries = dictionaryEntries(
    [{ name: "city", kind: "text" }, { name: "amount", kind: "number" }],
    [{ name: "city", unique: 4, empty: 1, sampled: 10, top: [["Puebla", 3]] }],
  );
  assert.equal(filterDictionary(entries, "city").length, 1);
  assert.equal(filterDictionary(entries, "number").length, 1);
  assert.equal(filterDictionary(entries, "puebla").length, 1);
  assert.equal(filterDictionary(entries, "").length, 2);
  assert.equal(dictionarySummary(entries), "2 列 · 1 列有空值");
});
