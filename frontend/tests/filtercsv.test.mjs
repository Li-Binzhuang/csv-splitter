// Filter CSV: one row per clause plus a mode line.
import test from "node:test";
import assert from "node:assert/strict";
import { buildFilterCsv, filterCsvName } from "../src/lib/filtercsv.ts";

test("filter csv has one row per chip", () => {
  const csv = buildFilterCsv(["city=Puebla", "amount>=1000", "note empty"], "any");
  const lines = csv.split("\r\n");
  assert.equal(lines.length, 5);
  assert.equal(lines[0], "序号,列,操作,值,说明");
  assert.equal(lines[1], "1,city,=,Puebla,city 等于 Puebla");
  assert.equal(lines[2], "2,amount,>=,1000,amount 不小于 1000");
  assert.equal(lines[3], "3,note,empty,,note 为空");
  assert.equal(lines[4], "组合方式,任一满足（OR）");
  assert.equal(filterCsvName("data/orders.csv"), "orders-filters.csv");
});
