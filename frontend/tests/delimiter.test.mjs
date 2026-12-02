// Picking the delimiter by hand, and saying which one is in use.
import test from "node:test";
import assert from "node:assert/strict";
import { DELIMITER_OPTIONS, delimParam, delimiterLabel } from "../src/lib/delimiter.ts";

test("auto sends nothing; the rest send what the backend understands", () => {
  assert.equal(delimParam("auto"), undefined);
  assert.equal(delimParam(","), ",");
  assert.equal(delimParam("tab"), "tab");
  assert.equal(delimParam(";"), ";");
  assert.equal(delimParam("|"), "|");
});

test("every option is offered once, with a readable label", () => {
  const ids = DELIMITER_OPTIONS.map((option) => option.id);
  assert.deepEqual(ids, ["auto", ",", "tab", ";", "|"]);
  for (const option of DELIMITER_OPTIONS) assert.ok(option.label.length > 0, option.id);
});

test("the reader's answer reads like the menu", () => {
  assert.equal(delimiterLabel("\t"), "制表符");
  assert.equal(delimiterLabel("tab"), "制表符");
  assert.equal(delimiterLabel(";"), "分号");
  assert.equal(delimiterLabel("|"), "竖线");
  assert.equal(delimiterLabel(","), "逗号");
  assert.equal(delimiterLabel(""), "");
});
