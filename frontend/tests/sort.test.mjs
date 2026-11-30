// Header sort cycles and the order= string it produces.
import test from "node:test";
import assert from "node:assert/strict";
import { nextSort, orderFor, sortArrow, sortFromOrder, sortLabel, sortOrderFor } from "../src/lib/sort.ts";

test("a new column starts ascending, then desc, then clears", () => {
  assert.deepEqual(nextSort(null, "amount"), { column: "amount", direction: "asc" });
  assert.deepEqual(nextSort({ column: "amount", direction: "asc" }, "amount"), {
    column: "amount",
    direction: "desc",
  });
  assert.equal(nextSort({ column: "amount", direction: "desc" }, "amount"), null);
});

test("switching columns restarts at ascending", () => {
  assert.deepEqual(nextSort({ column: "amount", direction: "desc" }, "city"), {
    column: "city",
    direction: "asc",
  });
});

test("order strings match what /rows accepts", () => {
  assert.equal(orderFor(null), "");
  assert.equal(orderFor({ column: "amount", direction: "asc" }), "amount:asc");
  assert.equal(orderFor({ column: "amount", direction: "desc" }), "amount:desc");
});

test("parsing and arrows", () => {
  assert.deepEqual(sortFromOrder("amount:desc,id:asc"), { column: "amount", direction: "desc" });
  assert.deepEqual(sortFromOrder(""), null);
  assert.equal(sortArrow({ column: "amount", direction: "desc" }, "amount"), " ▼");
  assert.equal(sortArrow(null, "amount"), "");
});

test("the column menu can sort directly in either direction", () => {
  assert.equal(sortOrderFor("amount", "desc"), "amount:desc");
  assert.equal(sortOrderFor("city", "asc"), "city:asc");
  assert.equal(sortLabel("asc"), "按本列升序");
  assert.equal(sortLabel("desc"), "按本列降序");
});
