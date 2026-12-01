// The export link must carry the view and the edited sheet.
import test from "node:test";
import assert from "node:assert/strict";
import { exportUrl } from "../src/lib/api.ts";

test("an export link asks for the edited sheet", () => {
  const url = exportUrl("t.csv");
  assert.match(url, /export\?/);
  assert.match(url, /apply-edits=1/);
});

test("an export link keeps the filter and the row cap", () => {
  const url = exportUrl("t.csv", { where: "city=CDMX|amount>=10", limit: 500 });
  const query = new URL(url).searchParams;
  assert.equal(query.get("where"), "city=CDMX|amount>=10");
  assert.equal(query.get("limit"), "500");
  assert.equal(query.get("apply-edits"), "1");
});

test("csv is the default format, so it is not spelled out", () => {
  const query = new URL(exportUrl("t.csv", { format: "csv" })).searchParams;
  assert.equal(query.get("format"), null);
  const xlsx = new URL(exportUrl("t.csv", { format: "xlsx" })).searchParams;
  assert.equal(xlsx.get("format"), "xlsx");
});

test("tsv is spelled out in the link, like the other non-csv formats", () => {
  const query = new URL(exportUrl("t.csv", { format: "tsv" })).searchParams;
  assert.equal(query.get("format"), "tsv");
  assert.equal(query.get("apply-edits"), "1");
});

test("an encoding rides along with the format", () => {
  const query = new URL(exportUrl("t.csv", { format: "csv", encoding: "gbk" })).searchParams;
  assert.equal(query.get("encoding"), "gbk");
  assert.equal(query.get("apply-edits"), "1");
  // No encoding asked for means no encoding parameter at all.
  assert.equal(new URL(exportUrl("t.csv")).searchParams.get("encoding"), null);
});
