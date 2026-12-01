// Import source filename label.
import test from "node:test";
import assert from "node:assert/strict";
import { hasImportSource, importSourceLabel } from "../src/lib/favimportname.ts";

test("import preview names its source file", () => {
  assert.equal(importSourceLabel("filters.json"), "来源文件：filters.json");
  assert.equal(importSourceLabel(""), "");
  assert.equal(hasImportSource("filters.json"), true);
  assert.equal(hasImportSource(""), false);
});
