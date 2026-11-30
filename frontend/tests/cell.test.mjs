// Cell drawer labels: empty cells, row keys and 1-based positions.
import test from "node:test";
import assert from "node:assert/strict";
import { describeCell, displayValue, keyLabel, positionLabel } from "../src/lib/cell.ts";

const cell = { row: 2, column: "city", value: "berlin", key: "b:1", total: 6003 };

test("empty cells are labelled, not blank", () => {
  assert.equal(displayValue(cell), "berlin");
  assert.equal(displayValue({ ...cell, value: "" }), "(empty)");
});

test("row keys name their family", () => {
  assert.equal(keyLabel("b:12"), "base 12");
  assert.equal(keyLabel("v:3"), "virtual 3");
  assert.equal(keyLabel(""), "(unnamed row)");
  assert.equal(keyLabel("x:1"), "x:1");
});

test("position and description keep the API's 1-based row", () => {
  assert.equal(positionLabel(cell), "row 2 of 6003");
  assert.equal(describeCell(cell), "city · row 2 of 6003 · base 1");
});
