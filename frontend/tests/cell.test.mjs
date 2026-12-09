// Cell drawer labels: empty cells, row keys and 1-based positions.
import test from "node:test";
import assert from "node:assert/strict";
import { describeCell, displayValue, keyLabel, positionLabel } from "../src/lib/cell.ts";

const cell = { row: 2, column: "city", value: "berlin", key: "b:1", total: 6003 };

test("empty cells are labelled, not blank", () => {
  assert.equal(displayValue(cell), "berlin");
  assert.equal(displayValue({ ...cell, value: "" }), "（空）");
});

test("row keys name their family", () => {
  assert.equal(keyLabel("b:12"), "原生第 12 行");
  assert.equal(keyLabel("v:3"), "插入第 3 行");
  assert.equal(keyLabel(""), "（未命名行）");
  assert.equal(keyLabel("x:1"), "x:1");
});

test("position and description keep the API's 1-based row", () => {
  assert.equal(positionLabel(cell), "第 2 行 / 共 6,003 行");
  assert.equal(describeCell(cell), "city · 第 2 行 / 共 6,003 行 · 原生第 1 行");
});
