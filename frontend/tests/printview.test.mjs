// Print preview: scope text, page estimate and document title.
import test from "node:test";
import assert from "node:assert/strict";
import { pageCount, printSummary, printTitle } from "../src/lib/printview.ts";

test("the summary names the filter and the window size", () => {
  assert.equal(
    printSummary({ path: "big.csv", where: "city=Puebla", order: "", visible: 38 }),
    "big.csv · 筛选 city=Puebla · 当前窗口 38 行",
  );
  assert.equal(
    printSummary({ path: "orders.csv", where: "", order: "amount:desc", visible: 10 }),
    "orders.csv · 排序 amount:desc · 当前窗口 10 行",
  );
});

test("page count is one for a window that fits and zero for nothing", () => {
  assert.equal(pageCount(40), 1);
  assert.equal(pageCount(80), 2);
  assert.equal(pageCount(0), 0);
  assert.equal(pageCount(1, 10), 1);
});

test("the document title uses the sheet name", () => {
  assert.equal(printTitle("sub/big.csv"), "csvx · big.csv");
  assert.equal(printTitle(""), "csvx");
});
