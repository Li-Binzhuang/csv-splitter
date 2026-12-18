// Splitting an export that cannot leave in one file.
import test from "node:test";
import assert from "node:assert/strict";
import { PART_FORMATS, encodingOptionsFor, exportParts, partFileName, partsLead, quickPartLinks, zipPackLabel } from "../src/lib/exportparts.ts";

test("25 rows in volumes of 10 is three volumes, the last one short", () => {
  const parts = exportParts(25, 10);
  assert.deepEqual(
    parts.map((part) => [part.index, part.start, part.count]),
    [
      [1, 0, 10],
      [2, 10, 10],
      [3, 20, 5],
    ],
  );
  assert.equal(parts[1].label, "第 2 卷 · 第 11–20 行");
  assert.equal(parts[2].label, "第 3 卷 · 第 21–25 行");
});

test("a sheet that fits is one volume, and the line says so", () => {
  assert.equal(exportParts(7, 10).length, 1);
  assert.match(partsLead(7, 10), /一次就能导完/);
});

test("the 5,000,000-row fixture needs 50 volumes", () => {
  const parts = exportParts(5_000_000, 100_000);
  assert.equal(parts.length, 50);
  assert.equal(parts.at(-1).start, 4_900_000);
  assert.equal(parts.at(-1).count, 100_000);
  // The dialog must name the count the pack request has to carry, not "50 times".
  assert.match(partsLead(5_000_000, 100_000), /需要 50 卷/);
  assert.match(partsLead(5_000_000, 100_000), /每卷最多 100,000 行/);
});

test("nothing to export, and no divide-by-zero", () => {
  assert.deepEqual(exportParts(0, 100), []);
  assert.match(partsLead(0), /没有可导出的行/);
  assert.equal(exportParts(5, 0).length, 5);
});

test("volume files never collide", () => {
  assert.equal(partFileName("data/orders.csv", "csv", 2), "orders-part2.csv");
  assert.equal(partFileName("/a/b/big.csv", "xlsx", 1), "big-part1.xlsx");
  assert.equal(partFileName("big.csv", "csv", 3, "gbk"), "big-part3-gbk.csv");
  assert.equal(partFileName("big.csv", "csv", 1, "utf-8"), "big-part1.csv");
});

test("only the text formats offer an encoding", () => {
  assert.deepEqual(encodingOptionsFor("csv").map((option) => option.id), ["utf-8", "gbk"]);
  assert.deepEqual(encodingOptionsFor("tsv").map((option) => option.id), ["utf-8", "gbk"]);
  // xlsx is a zip of UTF-8 XML and JSON is defined as UTF-8: a GBK button would be a lie.
  assert.deepEqual(encodingOptionsFor("xlsx").map((option) => option.id), ["utf-8"]);
  assert.deepEqual(encodingOptionsFor("json").map((option) => option.id), ["utf-8"]);
  assert.deepEqual(encodingOptionsFor("ndjson").map((option) => option.id), ["utf-8"]);
  assert.deepEqual(PART_FORMATS.map((format) => format.id), ["csv", "tsv", "xlsx", "json", "ndjson"]);
});

test("every format names its volumes distinctly", () => {
  const names = ["csv", "tsv", "xlsx", "json", "ndjson"].map((format) => partFileName("big.csv", format, 2));
  assert.deepEqual(names, [
    "big-part2.csv",
    "big-part2.tsv",
    "big-part2.xlsx",
    "big-part2.json",
    "big-part2.ndjson",
  ]);
});

// --- IQ: column choice, batch progress, single-volume retry -----------------
test("choosing a subset of columns becomes a columns= request", async () => {
  const { partsColumnsParam, partsColumnOrder } = await import("../src/lib/exportparts.ts");
  const all = ["id", "city", "amount"];
  assert.equal(partsColumnsParam(all, all), undefined, "全部选中就不必带参数");
  assert.equal(partsColumnsParam(["city", "amount"], all), "city,amount");
  // Order is what the user picked, not what the sheet has.
  assert.equal(partsColumnsParam(["amount", "city"], all), "amount,city");
  assert.deepEqual(partsColumnOrder(["amount", "city"], all), ["amount", "city"]);
  assert.equal(partsColumnsParam([], all), undefined, "一个不选等于整表");
});

test("a batch delivers each volume once and counts the rows it handed over", async () => {
  const { emptyBatch, nextPart, pendingParts, recordPartDone, recordPartFailed, batchProgress } = await import(
    "../src/lib/exportparts.ts"
  );
  const parts = [
    { index: 1, count: 100_000, start: 0 },
    { index: 2, count: 100_000, start: 100_000 },
    { index: 3, count: 50_000, start: 200_000 },
  ];
  let state = emptyBatch();
  assert.equal(nextPart(parts, state).index, 1);
  state = recordPartDone(state, parts[0]);
  assert.equal(batchProgress(parts, state), "卷 1/3 · 已交付 100,000 行");
  state = recordPartDone(state, parts[0]);
  assert.equal(state.rowsDelivered, 100_000, "同一卷不会重复计数");
  assert.deepEqual(pendingParts(parts, state).map((p) => p.index), [2, 3]);
});

test("a failed volume is retried alone, and finished ones stay finished", async () => {
  const { emptyBatch, nextPart, recordPartDone, recordPartFailed, batchProgress } = await import(
    "../src/lib/exportparts.ts"
  );
  const parts = [
    { index: 1, count: 10, start: 0 },
    { index: 2, count: 10, start: 10 },
    { index: 3, count: 10, start: 20 },
  ];
  let state = recordPartDone(emptyBatch(), parts[0]);
  state = recordPartFailed(state, parts[1], "网络中断");
  assert.deepEqual(state.failed.map((f) => f.index), [2]);
  assert.deepEqual(state.done, [1], "已完成的卷不被清空");
  assert.equal(nextPart(parts, state).index, 2, "下一步重试的就是失败的那一卷");
  state = recordPartDone(state, parts[1]);
  assert.deepEqual(state.failed, []);
  assert.equal(batchProgress(parts, state), "卷 2/3 · 已交付 20 行");
});

// Fifty volumes should be one download, not fifty: the server can stream them into a zip.
// `archive=zip` packs a plain copy of the sheet and answers 400 for `where`/`order`/`columns`/
// `format`/`encoding`, so the URL must carry none of them: a filtered pack with `where=` is a
// guaranteed failure, which is exactly the bug this asserts against.
test("the zip export asks for the archive and the volume count", async () => {
  const { zipExportUrl } = await import("../src/lib/filteredexport.ts");
  const url = zipExportUrl({ path: "big.csv", where: "city=Puebla", order: "city:desc", mode: "all" }, 50);
  assert.match(url, /archive=zip/);
  assert.match(url, /parts=50/);
  assert.ok(!url.includes("where"), "打包不收 where：带上必定 400");
  assert.ok(!url.includes("order"), "打包不收 order：带上必定 400");
  assert.ok(!url.includes("columns="), "打包不收 columns：选了列只能逐卷下载");
  assert.ok(!url.includes("format="), "打包只写 CSV，format 参数不该出现");
  assert.ok(!url.includes("encoding="), "打包只写 UTF-8，GBK 只能逐卷下载");
  assert.ok(!url.includes("limit="), "打包时不该逐卷限流");
});

// A refused pack used to surface as a bare "HTTP 400", which told the user nothing about
// which of the four conditions they had tripped.
test("a refused pack says why in words, not in a status code", async () => {
  const { zipFailureText } = await import("../src/lib/filteredexport.ts");
  const bad = zipFailureText(400);
  assert.match(bad, /未筛选/);
  assert.match(bad, /逐卷下载/);
  assert.ok(!/^\s*HTTP 400\s*$/.test(bad), "不许把状态码原样递给用户");
  assert.match(zipFailureText(400, "archive=zip only packages a plain copy"), /服务端/);
  assert.match(zipFailureText(422), /只有 CSV 分卷可以/);
  const packFailure = zipFailureText(500);
  assert.match(packFailure, /逐卷下载/, "the exit stays");
  assert.ok(!/HTTP/.test(packFailure), "no bare status code reaches the reader");
});

test("the archive is named after the sheet and its volume count", async () => {
  const { zipExportName } = await import("../src/lib/filteredexport.ts");
  const name = zipExportName("data/big.csv", 50);
  assert.equal(name, "big-50卷.zip", "必须与服务端 serve 的命名一致");
});

// Same matrix as `crates/cli/tests/serve.rs::an_export_is_named_after_the_sheet_and_its_encoding`.
// Two implementations, one contract: a name the user sees before the bytes arrive has to be
// the name the file gets on disk.
test("the export name matches the server's matrix", async () => {
  const { exportFileName } = await import("../src/lib/filteredexport.ts");
  assert.equal(exportFileName("orders.csv", "csv"), "orders.csv");
  assert.equal(exportFileName("orders.csv", "csv", "gbk"), "orders-gbk.csv");
  assert.equal(exportFileName("orders.csv", "xlsx"), "orders.xlsx");
  assert.equal(exportFileName("orders.csv", "json"), "orders.json");
  assert.equal(exportFileName("orders.csv", "tsv"), "orders.tsv");
  assert.equal(exportFileName("订单.csv", "csv"), "订单.csv", "中文名保持原样");
  assert.equal(exportFileName("data/orders.csv", "ndjson"), "orders.ndjson", "子目录不带进名字");
});

// The bug this encodes: the app asked Chrome to save `订单..csv` — a name Explorer offers to
// rename rather than open.
test("a download name never carries a double dot", async () => {
  const { exportDownloadName, normaliseDownloadName } = await import("../src/lib/filteredexport.ts");
  const fromDisposition = (header) => (header ? header.match(/filename="([^"]+)"/)?.[1] ?? null : null);
  assert.equal(
    exportDownloadName({ disposition: 'attachment; filename="订单..csv"', path: "订单.csv", format: "csv", fromDisposition }),
    "订单.csv",
  );
  assert.equal(normaliseDownloadName("订单.", "csv"), "订单.csv");
  assert.equal(normaliseDownloadName("orders", "xlsx"), "orders.xlsx");
  assert.equal(normaliseDownloadName("orders-gbk.csv", "csv"), "orders-gbk.csv");
});

// The same double-dot class of bug lives in the volume names: `订单.` + `-part1` is a file
// nobody can open by double-clicking.
test("volume names never carry a double dot either", async () => {
  const { partFileName } = await import("../src/lib/exportparts.ts");
  assert.equal(partFileName("orders.csv", "csv", 1), "orders-part1.csv");
  assert.equal(partFileName("orders.csv", "csv", 2, "gbk"), "orders-part2-gbk.csv");
  assert.equal(partFileName("订单.csv", "csv", 3), "订单-part3.csv");
  assert.equal(partFileName("订单.csv", "xlsx", 1, "gbk"), "订单-part1.xlsx", "xlsx 自带编码，不加后缀");
  assert.ok(!partFileName("订单..csv", "csv", 1).includes(".."), "双点已清掉");
});

test("the pack button says how many volumes the archive will hold", () => {
  // The server refuses a `parts` below the sheet's volume count, so the button that sends
  // that number must show it: "a ZIP" hid the 50 files behind it.
  assert.equal(zipPackLabel(50), "打包成一个 ZIP 下载（50 卷）");
  assert.equal(zipPackLabel(0), "打包成一个 ZIP 下载（1 卷）");
  assert.match(zipPackLabel(2.9), /（2 卷）/);
});

// A volume is a file the user keeps, so "fewer, bigger files" is a fair request. The
// 100,000 rows was the single-file reading cap leaking into the volume dialog.
test("a volume can be asked to hold more than the reading cap", async () => {
  const { exportParts, partsLead } = await import("../src/lib/exportparts.ts");
  const { DEFAULT_PART_LIMIT, PART_LIMITS, normalizePartLimit, partLimitLabel } = await import(
    "../src/lib/exportlimit.ts"
  );
  assert.deepEqual([...PART_LIMITS], [100_000, 200_000, 500_000]);
  assert.equal(DEFAULT_PART_LIMIT, 100_000);
  // Whatever arrives from a <select> is a string; the whitelist decides.
  assert.equal(normalizePartLimit("200000"), 200_000);
  assert.equal(normalizePartLimit(500_000), 500_000);
  assert.equal(normalizePartLimit("1000"), 100_000, "a single-file cap is not a volume size");
  assert.equal(partLimitLabel(200_000), "每卷 200,000 行");

  const fiveMillion = exportParts(5_000_000, 500_000);
  assert.equal(fiveMillion.length, 10, "5M rows in 500,000-row volumes is ten files, not fifty");
  assert.equal(fiveMillion.at(-1).count, 500_000);
  assert.match(partsLead(5_000_000, 500_000), /需要 10 卷（每卷最多 500,000 行/);
});

// The pack request counts volumes with one limit; if the frontend drops it the server
// computes 50 and refuses the 10 the dialog showed.
test("the pack URL carries the volume size the list was built from", async () => {
  const { zipExportUrl } = await import("../src/lib/filteredexport.ts");
  const scope = { path: "big.csv", where: "", order: "" };
  const params = new URL(zipExportUrl(scope, 10, 500_000), "http://x").searchParams;
  assert.equal(params.get("archive"), "zip");
  assert.equal(params.get("parts"), "10");
  assert.equal(params.get("limit"), "500000");
  // No limit given (old callers): the URL stays exactly as it was.
  assert.equal(new URL(zipExportUrl(scope, 10), "http://x").searchParams.get("limit"), null);
});

// A short last volume is not one of the sizes the cap list knows. Normalising its row
// count fell back to 100,000 and cut the tail off the file.
test("a size the cap list does not know is not rewritten to the fallback", async () => {
  const { normalizeExportLimitAny } = await import("../src/lib/exportlimit.ts");
  assert.equal(normalizeExportLimitAny(500_000), 500_000);
  assert.equal(normalizeExportLimitAny(200_000), 200_000);
  assert.equal(normalizeExportLimitAny("1000"), 1_000, "the columns dialog keeps its own sizes");
  assert.equal(normalizeExportLimitAny("nonsense"), 100_000);
});

// Two volumes is the case where "download volume 1" and "download volume 2" are the whole
// job; the user had to go find the list at the bottom of the dialog to do it.
test("two or three volumes get their own buttons, fifty get none", () => {
  assert.deepEqual(quickPartLinks(exportParts(150_000, 100_000)).map((part) => part.index), [1, 2]);
  const three = exportParts(250_000, 100_000);
  assert.equal(three.length, 3);
  assert.deepEqual(quickPartLinks(three).map((part) => part.index), [1, 2, 3]);
  assert.deepEqual(quickPartLinks(exportParts(5_000_000, 100_000)), []);
  // One volume has nothing to pick between; the plain export buttons already cover it.
  assert.deepEqual(quickPartLinks(exportParts(7, 10)), []);
});

// Wiring, not just the helper: a test on the helper alone would stay green if the dialog
// never called it.
test("the partition dialog renders the quick volume buttons it computes", async () => {
  const { readFileSync } = await import("node:fs");
  const table = readFileSync(new URL("../src/components/DataTable.tsx", import.meta.url), "utf8");
  assert.match(table, /quickPartLinks\(/, "the dialog must call quickPartLinks");
  assert.match(table, /下载第 \{part\.index\} 卷/, "each quick button must name its volume");
});

// A typed volume number must mean the same volume as the list row with that number.
test("a typed volume number resolves to the list row it names", async () => {
  const { exportParts, partAt } = await import("../src/lib/exportparts.ts");
  const parts = exportParts(500_000, 10_000);
  assert.equal(parts.length, 50);
  assert.equal(partAt(parts, 37)?.index, 37);
  assert.equal(partAt(parts, 1)?.index, 1);
  assert.equal(partAt(parts, 51), null);
  assert.equal(partAt(parts, 0), null);
  assert.equal(partAt(parts, 3.8)?.index, 3);
});

// 「最多 100,000 行」 leaves the reader without an answer when their filter matches more. The refusal
// must name the way that works: the volume buttons, which honour the filter.
test("a filtered pack refusal points at the volumes that do work", async () => {
  const { readFileSync } = await import("node:fs");
  const source = readFileSync(new URL("../src/components/DataTable.tsx", import.meta.url), "utf8");
  assert.match(source, /打包只能装未筛选的整表/);
  assert.match(source, /每一卷都按当前筛选/);
  assert.match(source, /逐卷下载/);
});
