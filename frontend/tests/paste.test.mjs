// Paste TSV: shape, anchored ops and refusal of values the wire cannot carry.
import test from "node:test";
import assert from "node:assert/strict";
import { buildPastePlan, parseTsv, pasteShape } from "../src/lib/paste.ts";

const columns = ["a", "b", "c"];

test("TSV rows split on tabs and ignore one trailing newline", () => {
  assert.deepEqual(parseTsv("x\ty\n1\t2\n"), [["x", "y"], ["1", "2"]]);
  assert.deepEqual(pasteShape("x\ty\n1\t2"), { rows: 2, cols: 2, cells: 4 });
});

test("cells anchor at the selected cell", () => {
  const plan = buildPastePlan("x\ty\n1\t2", 4, 1, columns, 100);
  assert.equal(plan.error, null);
  assert.equal(plan.ops, "set:5:b:x;set:5:c:y;set:6:b:1;set:6:c:2");
  assert.equal(plan.cells, 4);
});

test("pastes that would leave the sheet or its columns are refused", () => {
  assert.match(buildPastePlan("x\ty", 0, 2, columns, 10).error ?? "", /last column/);
  assert.match(buildPastePlan("1\n2", 9, 0, columns, 10).error ?? "", /超出最后一行/);
});

test("a semicolon in a value cannot be represented, so nothing is planned", () => {
  const plan = buildPastePlan("a;b\tc", 0, 0, columns, 100);
  assert.equal(plan.ops, "");
  // The message is read by the person pasting, so it names the cell in Chinese rather than
  // saying "row 1, column 1 contains ';'".
  assert.match(plan.error ?? "", /第 1 行、第 1 列含有分号/);
  assert.equal(buildPastePlan("", 0, 0, columns, 100).error, "没有可粘贴的内容");
});
