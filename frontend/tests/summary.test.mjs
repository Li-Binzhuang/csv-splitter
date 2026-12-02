// Footer summary labels: counts and filters, no recomputation.
import test from "node:test";
import assert from "node:assert/strict";
import { summaryLine } from "../src/lib/summary.ts";

test("a plain sheet says nothing: the count is already on the line above", () => {
  assert.equal(
    summaryLine({ total: 120000, columns: 4, matched: null, where: "", order: "", operations: 0, edited: false }),
    "",
  );
  assert.equal(
    summaryLine({ total: 1, columns: 1, matched: null, where: "", order: "", operations: 0, edited: false }),
    "",
  );
});

test("a filter adds the matched count, unknown becomes ?", () => {
  const base = { total: 6003, columns: 3, order: "", operations: 0, edited: false };
  assert.match(summaryLine({ ...base, matched: 1, where: "name=alpha" }), /已筛选 1 行/);
  assert.match(summaryLine({ ...base, matched: null, where: "x=1" }), /已筛选 \? 行/);
});

test("order and journal edits are reported", () => {
  const line = summaryLine({
    total: 6003,
    columns: 3,
    matched: null,
    where: "",
    order: "amount:desc",
    operations: 2,
    edited: true,
  });
  assert.match(line, /已排序 amount 降序/);
  assert.match(line, /2 次编辑/);
});

test("edited without operations omits the journal clause", () => {
  const line = summaryLine({
    total: 10,
    columns: 2,
    matched: null,
    where: "",
    order: "",
    operations: 0,
    edited: true,
  });
  assert.equal(line, "");
});

test("升序 and multiple columns read as words, not as a query token", async () => {
  const { orderLabel } = await import("../src/lib/summary.ts");
  assert.equal(orderLabel("amount:asc"), "amount 升序");
  assert.equal(orderLabel("city:desc,amount:asc"), "city 降序，amount 升序");
  assert.equal(orderLabel("amount"), "amount 升序");
  assert.equal(orderLabel(""), "");
});
