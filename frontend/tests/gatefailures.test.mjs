// The gate's failure lines are written for the CLI: `rows 2 < minimum 100`. The app shows
// them, so they have to read like sentences; unknown lines pass through unchanged.
import test from "node:test";
import assert from "node:assert/strict";
import { gateFailureText } from "../src/lib/gatefailures.ts";

test("the three gate failure shapes read as sentences", () => {
  assert.equal(gateFailureText("rows 2 < minimum 100"), "行数不够：现在 2 行，要求至少 100 行");
  assert.equal(gateFailureText("empty 1 > maximum 0"), "空值太多：现在 1 个，最多允许 0 个");
  assert.equal(gateFailureText("unique column has duplicates"), "唯一列里出现了重复值");
  assert.equal(
    gateFailureText("unique column has duplicates across files"),
    "唯一列在多张表之间出现了重复值",
  );
  // An unknown check must survive rather than vanish from the report.
  assert.equal(gateFailureText("some future check failed"), "some future check failed");
});
