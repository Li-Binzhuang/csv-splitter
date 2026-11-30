// Date range: ISO validation, inclusive clauses, column discovery and hints.
import test from "node:test";
import assert from "node:assert/strict";
import { dateColumns, dateRangeClauses, isIsoDate, rangeHint } from "../src/lib/daterange.ts";

test("ISO dates only, inclusive start and end clauses", () => {
  assert.equal(isIsoDate("2026-03-10"), true);
  assert.equal(isIsoDate("2026-3-10"), false);
  assert.equal(isIsoDate("2026-02-30"), false);
  assert.deepEqual(dateRangeClauses("ts", "2026-03-01", "2026-03-31"), [
    "ts>=2026-03-01",
    "ts<=2026-03-31",
  ]);
  assert.deepEqual(dateRangeClauses("ts", "", "2026-03-31"), ["ts<=2026-03-31"]);
  assert.deepEqual(dateRangeClauses("ts", "2026-03-31", "2026-03-01"), []);
  assert.deepEqual(dateRangeClauses("ts", "not-a-date", ""), []);
});

test("date-like columns and hints", () => {
  assert.deepEqual(
    dateColumns([
      { name: "id", kind: "number" },
      { name: "ts", kind: "mixed" },
      { name: "day", kind: "date" },
      { name: "note", kind: "text" },
    ]),
    ["ts", "day"],
  );
  assert.equal(rangeHint("", ""), "选择起止日期后应用");
  assert.equal(rangeHint("2026-03-31", "2026-03-01"), "起始日期晚于结束日期");
  assert.equal(rangeHint("2026-03-01", "2026-03-31"), "2026-03-01 至 2026-03-31（含两端）");
});
