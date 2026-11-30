// Style batches: which columns, the label, and the store write.
import test from "node:test";
import assert from "node:assert/strict";
import { applyStyleBatch, batchLabel, isNumericKind, targetColumns } from "../src/lib/stylebatch.ts";
import { styleFor } from "../src/lib/columnstyle.ts";

const columns = ["id", "city", "amount", "qty", "note", "ts"];
const kinds = { id: "number", city: "text", amount: "number", qty: "integer", note: "text", ts: "date" };

test("numeric and text targets split by the schema kinds", () => {
  assert.deepEqual(targetColumns(columns, kinds, "numeric"), ["id", "amount", "qty"]);
  assert.deepEqual(targetColumns(columns, kinds, "text"), ["city", "note"], "dates are neither");
  assert.equal(isNumericKind("float"), true);
  assert.equal(isNumericKind("date"), false);
});

test("one style lands on every target column", () => {
  const store = applyStyleBatch({}, "big.csv", ["id", "amount"], {
    align: "right",
    bold: true,
    color: "#1f6feb",
  });
  assert.deepEqual(styleFor(store, "big.csv", "id"), { align: "right", bold: true, color: "#1f6feb" });
  assert.deepEqual(styleFor(store, "big.csv", "amount"), { align: "right", bold: true, color: "#1f6feb" });
  assert.deepEqual(styleFor(store, "big.csv", "city"), { align: "left", bold: false, color: "" });
});

test("the label says how many columns receive the style", () => {
  assert.equal(batchLabel("numeric", 3), "套用到 3 个数值列");
  assert.equal(batchLabel("text", 2), "套用到 2 个文本列");
});
