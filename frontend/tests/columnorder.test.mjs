// Column order: normalisation, moves and validation against the header.
import test from "node:test";
import assert from "node:assert/strict";
import { applyOrder, moveColumn, normalizeOrder, orderLabel } from "../src/lib/columnorder.ts";

test("stored names that vanished are dropped and new columns appended", () => {
  assert.deepEqual(normalizeOrder(["a", "b", "c"], ["c", "gone"]), ["c", "a", "b"]);
  assert.deepEqual(normalizeOrder(["a", "b"], []), ["a", "b"]);
});

test("dropping a header on another moves it to that position", () => {
  const order = ["id", "city", "amount"];
  assert.deepEqual(moveColumn(order, "amount", "id"), ["amount", "id", "city"]);
  assert.deepEqual(moveColumn(order, "id", "amount"), ["city", "amount", "id"]);
  assert.deepEqual(moveColumn(order, "id", "id"), order);
});

test("applyOrder keeps one entry per live column", () => {
  assert.deepEqual(applyOrder(["a", "b"], ["b"]), ["b", "a"]);
  assert.equal(orderLabel(["a", "b", "c", "d"]), "a · b · c +1");
});
