// Summary export: escaping, filename and label.
import test from "node:test";
import assert from "node:assert/strict";
import { buildCsv, csvCell, summaryFilename, summaryLabel } from "../src/lib/pivotcsv.ts";

test("quotes only when a cell needs them", () => {
  assert.equal(csvCell("plain"), "plain");
  assert.equal(csvCell("a,b"), '"a,b"');
  assert.equal(csvCell('say "hi"'), '"say ""hi"""');
  assert.equal(csvCell("two\nlines"), '"two\nlines"');
});

test("the CSV starts with the backend's header and keeps every row", () => {
  const text = buildCsv(["city", "sum"], [["Puebla", "100"], ["CDMX", "20"]]);
  assert.equal(text, "city,sum\nPuebla,100\nCDMX,20\n");
});

test("filenames and labels describe the summary", () => {
  assert.equal(summaryFilename("dir/big.csv"), "big.summary.csv");
  assert.equal(summaryFilename("orders.tsv"), "orders.summary.csv");
  assert.equal(summaryLabel(12, 3), "12 row(s) × 3 column(s)");
});
