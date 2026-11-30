// Cell notes: A1 addressing, empty-means-remove, per-sheet isolation.
import test from "node:test";
import assert from "node:assert/strict";
import {
  commentAddress,
  commentCount,
  getComment,
  setComment,
} from "../src/lib/comments.ts";
import { cellAddress } from "../src/lib/grid.ts";

test("addresses use the same labels the grid shows", () => {
  assert.equal(commentAddress(0, 0), cellAddress(0, 0));
  assert.equal(commentAddress(41, 2), "C43");
});

test("a note is stored and cleared by sheet and cell", () => {
  let store = setComment({}, "big.csv", 0, 0, "check this");
  assert.equal(getComment(store, "big.csv", 0, 0), "check this");
  assert.equal(getComment(store, "orders.csv", 0, 0), "");
  store = setComment(store, "big.csv", 0, 0, "   ");
  assert.equal(getComment(store, "big.csv", 0, 0), "");
  assert.equal(commentCount(store, "big.csv"), 0);
});

test("two cells can carry different notes", () => {
  let store = setComment({}, "big.csv", 0, 0, "a");
  store = setComment(store, "big.csv", 1, 1, "b");
  assert.equal(commentCount(store, "big.csv"), 2);
  assert.equal(getComment(store, "big.csv", 1, 1), "b");
});
