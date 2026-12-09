// Conversion form: filename, format metadata and the row limit.
import test from "node:test";
import assert from "node:assert/strict";
import {
  CONVERT_FORMATS,
  convertName,
  formatInfo,
  materialisesRows,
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


// CSV is a byte copy and streams every row; json, ndjson and xlsx are built row by row and
// go through the SQL path, which clamps at 100,000. Capping CSV would have truncated a
// download that used to be complete — the cap has to follow the format.
test("only the formats built row by row have a row ceiling", () => {
  assert.equal(materialisesRows("csv"), false, "a byte copy has no ceiling");
  assert.equal(materialisesRows("xlsx"), true);
  assert.equal(materialisesRows("json"), true);
  assert.equal(materialisesRows("ndjson"), true);
});

// The conversion dialog appended the raw body after "HTTP 400"; the sentence has to come from the
// shared refusal parser like every other surface.
test("a refused conversion says why, without the JSON", async () => {
  const { convertRefusal } = await import("../src/lib/convert.ts");
  const body = JSON.stringify({ error: "no such file inside the served directory" });
  const text = convertRefusal(400, body);
  assert.match(text, /这个文件不在服务目录里了/);
  assert.doesNotMatch(text, /\{/);
  assert.match(convertRefusal(500, "boom"), /生成失败：/);
});
