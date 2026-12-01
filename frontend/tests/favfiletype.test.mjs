// Import type guard accepts only .json.
import test from "node:test";
import assert from "node:assert/strict";
import { fileTypeError, fileTypeHint, isJsonFile } from "../src/lib/favfiletype.ts";

test("import guard accepts json only", () => {
  assert.equal(isJsonFile("filters.json"), true);
  assert.equal(isJsonFile("FILTERS.JSON"), true);
  assert.equal(isJsonFile("filters.csv"), false);
  assert.equal(fileTypeHint("filters.json"), "将读取该 JSON 收藏文件");
  assert.match(fileTypeHint("filters.csv"), /不是 JSON/);
  assert.equal(fileTypeError("filters.csv"), true);
  assert.equal(fileTypeError(""), false);
});
