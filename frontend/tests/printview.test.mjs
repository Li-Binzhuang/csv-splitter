// Print preview: scope text, page estimate and document title.
import test from "node:test";
import assert from "node:assert/strict";
import { defaultPrintConfig, normalizePrintConfig, pageCount, pageCountFor, printChrome, printPageRule, printSummary, printTitle, PRINT_STORE_V1 } from "../src/lib/printview.ts";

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

// Print settings: defaults, normalisation, page rule and page estimate.
test("print config defaults and normalisation", () => {
  const base = defaultPrintConfig("data/orders.csv");
  assert.equal(base.header, "csvx · orders.csv");
  assert.equal(base.orientation, "landscape");
  assert.equal(base.rowsPerPage, 40);
  const fixed = normalizePrintConfig({ pageSize: "Letter", orientation: "portrait", rowsPerPage: 999, footer: " 页脚 " }, "x.csv");
  assert.equal(fixed.pageSize, "Letter");
  assert.equal(fixed.orientation, "portrait");
  assert.equal(fixed.rowsPerPage, 40);
  assert.equal(fixed.footer, " 页脚 ");
  assert.equal(PRINT_STORE_V1, "csvx.print.v1");
});

test("page rule and estimate follow the config", () => {
  const config = { ...defaultPrintConfig("x.csv"), rowsPerPage: 30, pageSize: "Letter", orientation: "portrait" };
  assert.equal(printPageRule(config), "@page { size: Letter portrait; margin: 14mm; }");
  assert.equal(pageCountFor(90, config), 3);
  assert.equal(pageCountFor(0, config), 0);
  assert.deepEqual(printChrome({ ...config, header: " 表头 ", footer: " 页脚 " }), { header: "表头", footer: "页脚" });
});
