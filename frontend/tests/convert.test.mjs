// Conversion form: filename, format metadata and the row limit.
import test from "node:test";
import assert from "node:assert/strict";
import {
  CONVERT_FORMATS,
  convertName,
  formatInfo,
  rowLimit,
} from "../src/lib/convert.ts";

test("the target format decides the extension", () => {
  assert.equal(convertName("orders.csv", "xlsx"), "orders.xlsx");
  assert.equal(convertName("sub/big.csv", "json"), "big.json");
  assert.equal(convertName("big.csv", "ndjson"), "big.ndjson");
  assert.equal(convertName("data", "csv"), "data.csv");
});

test("format metadata covers the four export formats", () => {
  assert.equal(CONVERT_FORMATS.length, 4);
  assert.equal(formatInfo("xlsx")?.extension, ".xlsx");
  assert.equal(formatInfo("yaml"), null);
});

test("row limits are positive, clamped and blank means all", () => {
  assert.equal(rowLimit(""), undefined);
  assert.equal(rowLimit("0"), undefined);
  assert.equal(rowLimit("-5"), undefined);
  assert.equal(rowLimit("1000"), 1000);
  assert.equal(rowLimit("9999999"), 1_000_000);
  assert.equal(rowLimit("12.9"), 12);
});
