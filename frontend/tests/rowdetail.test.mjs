// Row detail: visible order, empty counts and copy text.
import test from "node:test";
import assert from "node:assert/strict";
import { copyableRow, detailSummary, rowDetail } from "../src/lib/rowdetail.ts";

const source = ["id", "city", "amount", "note"];

test("detail follows the visible order and keeps backend values aligned", () => {
  const fields = rowDetail(["amount", "id", "note"], ["amount", "id", "note"], ["7", "Puebla", "500", ""], source);
  assert.deepEqual(fields, [
    { column: "amount", value: "500" },
    { column: "id", value: "7" },
    { column: "note", value: "" },
  ]);
});

test("hidden columns and a missing row degrade safely", () => {
  const fields = rowDetail(source, ["id", "city"], undefined, source);
  assert.deepEqual(fields, [
    { column: "id", value: "" },
    { column: "city", value: "" },
  ]);
  assert.equal(fields.length, 2, "hidden amount/note stay out");
});

test("summary and copy text count empties", () => {
  const fields = rowDetail(source, source, ["7", "Puebla", "500", ""], source);
  assert.equal(detailSummary(41, fields), "row 42 · 4 column(s) · 1 empty");
  assert.equal(copyableRow(fields), "7\tPuebla\t500\t");
});
