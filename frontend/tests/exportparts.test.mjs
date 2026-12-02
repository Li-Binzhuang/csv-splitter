// Splitting an export that cannot leave in one file.
import test from "node:test";
import assert from "node:assert/strict";
import { PART_FORMATS, encodingOptionsFor, exportParts, partFileName, partsLead } from "../src/lib/exportparts.ts";

test("25 rows in volumes of 10 is three volumes, the last one short", () => {
  const parts = exportParts(25, 10);
  assert.deepEqual(
    parts.map((part) => [part.index, part.start, part.count]),
    [
      [1, 0, 10],
      [2, 10, 10],
      [3, 20, 5],
    ],
  );
  assert.equal(parts[1].label, "第 2 卷 · 第 11–20 行");
  assert.equal(parts[2].label, "第 3 卷 · 第 21–25 行");
});

test("a sheet that fits is one volume, and the line says so", () => {
  assert.equal(exportParts(7, 10).length, 1);
  assert.match(partsLead(7, 10), /一次就能导完/);
});

test("the 5,000,000-row fixture needs 50 volumes", () => {
  const parts = exportParts(5_000_000, 100_000);
  assert.equal(parts.length, 50);
  assert.equal(parts.at(-1).start, 4_900_000);
  assert.equal(parts.at(-1).count, 100_000);
  assert.match(partsLead(5_000_000, 100_000), /需要分 50 次/);
});

test("nothing to export, and no divide-by-zero", () => {
  assert.deepEqual(exportParts(0, 100), []);
  assert.match(partsLead(0), /没有可导出的行/);
  assert.equal(exportParts(5, 0).length, 5);
});

test("volume files never collide", () => {
  assert.equal(partFileName("data/orders.csv", "csv", 2), "orders-part2.csv");
  assert.equal(partFileName("/a/b/big.csv", "xlsx", 1), "big-part1.xlsx");
  assert.equal(partFileName("big.csv", "csv", 3, "gbk"), "big-part3-gbk.csv");
  assert.equal(partFileName("big.csv", "csv", 1, "utf-8"), "big-part1.csv");
});

test("only the text formats offer an encoding", () => {
  assert.deepEqual(encodingOptionsFor("csv").map((option) => option.id), ["utf-8", "gbk"]);
  assert.deepEqual(encodingOptionsFor("tsv").map((option) => option.id), ["utf-8", "gbk"]);
  // xlsx is a zip of UTF-8 XML and JSON is defined as UTF-8: a GBK button would be a lie.
  assert.deepEqual(encodingOptionsFor("xlsx").map((option) => option.id), ["utf-8"]);
  assert.deepEqual(encodingOptionsFor("json").map((option) => option.id), ["utf-8"]);
  assert.deepEqual(encodingOptionsFor("ndjson").map((option) => option.id), ["utf-8"]);
  assert.deepEqual(PART_FORMATS.map((format) => format.id), ["csv", "tsv", "xlsx", "json", "ndjson"]);
});

test("every format names its volumes distinctly", () => {
  const names = ["csv", "tsv", "xlsx", "json", "ndjson"].map((format) => partFileName("big.csv", format, 2));
  assert.deepEqual(names, [
    "big-part2.csv",
    "big-part2.tsv",
    "big-part2.xlsx",
    "big-part2.json",
    "big-part2.ndjson",
  ]);
});
