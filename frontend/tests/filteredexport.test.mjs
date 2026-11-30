// Filtered export: URL carries the scope, caption speaks without syntax.
import test from "node:test";
import assert from "node:assert/strict";
import { exportCaption, filteredExportUrl, hasFilter } from "../src/lib/filteredexport.ts";

const scope = { path: "big.csv", where: "city=Puebla|amount>=500", order: "amount:desc" };

test("the export URL carries path, where, order and the row cap", () => {
  const url = filteredExportUrl(scope);
  assert.match(url, /path=big\.csv/);
  assert.match(url, /where=city%3DPuebla%7Camount%3E%3D500/);
  assert.match(url, /order=amount%3Adesc/);
  assert.match(url, /limit=100000/);
  assert.match(filteredExportUrl(scope, "xlsx"), /format=xlsx/);
});

test("the caption names the filter and the order in Chinese", () => {
  assert.equal(
    exportCaption(scope),
    "筛选：city 等于 Puebla 且 amount 不小于 500；排序：amount 降序；最多 100,000 行",
  );
  assert.equal(hasFilter({ path: "x.csv", where: "", order: "" }), false);
});

test("an unfiltered export still explains its cap", () => {
  assert.equal(exportCaption({ path: "x.csv", where: "", order: "" }), "最多 100,000 行");
});
