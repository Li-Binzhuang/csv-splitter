// Overview CSV export: header, quoting, filename.
import test from "node:test";
import assert from "node:assert/strict";
import { overviewCsv, overviewCsvName } from "../src/lib/overviewcsv.ts";

test("csv serialises the visible columns with ratios", () => {
  const rows = [
    { name: "id", kind: "number", empty: 0, distinct: 5000, sampled: 5000, top: [] },
    { name: 'a,b"c', kind: "text", empty: 1000, distinct: 2, sampled: 5000, top: [] },
  ];
  const lines = overviewCsv(rows).split("\n");
  assert.equal(lines[0], "name,kind,empty,distinct,sampled,empty_share,unique_share");
  assert.equal(lines[1], "id,number,0,5000,5000,0.0000,1.0000");
  assert.equal(lines[2], '"a,b""c",text,1000,2,5000,0.2000,0.0004');
  assert.equal(overviewCsvName("/data/big.csv"), "big-overview.csv");
});
