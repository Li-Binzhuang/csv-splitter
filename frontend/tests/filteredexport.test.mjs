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
    "筛选：city 等于 Puebla 且 amount 不小于 500；排序：amount 降序；每卷最多 100,000 行",
  );
  assert.equal(hasFilter({ path: "x.csv", where: "", order: "" }), false);
});

test("an unfiltered export still explains its cap", () => {
  assert.equal(exportCaption({ path: "x.csv", where: "", order: "" }), "每卷最多 100,000 行");
});

test("a downloaded export is named after the sheet, once", async () => {
  const { exportFileName } = await import("../src/lib/filteredexport.ts");
  // the bug: `${fileName}.${format}` produced orders.csv.csv
  assert.equal(exportFileName("big.csv", "csv"), "big.csv");
  assert.equal(exportFileName("orders.csv", "xlsx"), "orders.xlsx");
  assert.equal(exportFileName("dir/orders-cn.csv", "json"), "orders-cn.json");
  // GBK must not collide with the plain CSV in Downloads
  assert.equal(exportFileName("orders.csv", "csv", "gbk"), "orders-gbk.csv");
  assert.equal(exportFileName("orders.csv", "csv", "utf-8"), "orders.csv");
});

// The server's 422 now means several things: a format that cannot be packed, an encoding
// that cannot be transcoded, or too few volumes. Answering all of them with "这种格式不能
// 打包下载" told the user to change the wrong thing.
test("a refusal says what the server said, not what the status usually means", async () => {
  const { zipFailureText } = await import("../src/lib/filteredexport.ts");
  const tooFew = "这张表有 5000000 行，每卷 100000 行，需要 50 卷；parts 给的是 49。把 parts 提到 50，或分几次下载";
  assert.equal(zipFailureText(422, tooFew), `服务端：${tooFew}`);
  assert.equal(
    zipFailureText(400, "archive=zip only packages a plain copy"),
    "服务端：archive=zip only packages a plain copy",
  );
  // An older server sends no detail: the sentence still has to say something usable.
  assert.match(zipFailureText(422, null), /只有 CSV 分卷可以/);
  assert.match(zipFailureText(400, "  "), /未筛选、未选列/);
  const serverError = zipFailureText(500, "boom");
  assert.match(serverError, /服务端说：boom/, "the server's cause stays, without a bare status code");
  assert.ok(!/HTTP/.test(serverError));
});
