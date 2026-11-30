// Footer summary labels: counts and filters, no recomputation.
import test from "node:test";
import assert from "node:assert/strict";
import { summaryLine } from "../src/lib/summary.ts";

test("plain sheet shows rows and columns", () => {
  assert.equal(
    summaryLine({ total: 120000, columns: 4, matched: null, where: "", order: "", operations: 0, edited: false }),
    "120,000 rows · 4 columns",
  );
  assert.equal(
    summaryLine({ total: 1, columns: 1, matched: null, where: "", order: "", operations: 0, edited: false }),
    "1 rows · 1 column",
  );
});

test("a filter adds the matched count, unknown becomes ?", () => {
  const base = { total: 6003, columns: 3, order: "", operations: 0, edited: false };
  assert.match(summaryLine({ ...base, matched: 1, where: "name=alpha" }), /filtered 1/);
  assert.match(summaryLine({ ...base, matched: null, where: "x=1" }), /filtered \?/);
});

test("order and journal edits are reported", () => {
  const line = summaryLine({
    total: 6003,
    columns: 3,
    matched: null,
    where: "",
    order: "amount:desc",
    operations: 2,
    edited: true,
  });
  assert.match(line, /order amount:desc/);
  assert.match(line, /2 edits in journal/);
});

test("edited without operations omits the journal clause", () => {
  const line = summaryLine({
    total: 10,
    columns: 2,
    matched: null,
    where: "",
    order: "",
    operations: 0,
    edited: true,
  });
  assert.equal(line, "10 rows · 2 columns");
});
