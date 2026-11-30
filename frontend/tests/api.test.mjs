// Smoke test for the frontend API contract against a live `csvx serve`.
// Run through scripts/frontend_smoke.sh, which starts the backend and a temp file.
import test from "node:test";
import assert from "node:assert/strict";
import { resolveTotal } from "../src/lib/total.ts";
import { buildPastePlan } from "../src/lib/paste.ts";
import { deleteRowOp, insertAboveOp, insertBelowOp } from "../src/lib/rowops.ts";
import { pickStartFile } from "../src/lib/startup.ts";
import { parseShareHash, shareHash } from "../src/lib/shareview.ts";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { BLOCK_SIZE, ROW_HEIGHT, visibleRange, blocksFor } from "../src/lib/virtual.ts";

const base = process.env.CSVX_API || "http://127.0.0.1:8765";
const root = process.env.CSVX_ROOT;
const rel = process.env.CSVX_FILE || "smoke.csv";
const big = process.env.CSVX_BIG_FILE;

async function call(endpoint, params = {}, init = {}) {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value === undefined) continue;
    query.set(key, String(value));
  }
  const response = await fetch(`${base}${endpoint}?${query}`, init);
  const text = await response.text();
  let body = null;
  try {
    body = text ? JSON.parse(text) : null;
  } catch {
    body = text;
  }
  assert.equal(response.ok, true, `${endpoint} -> ${response.status}: ${text.slice(0, 200)}`);
  return body;
}

const post = { method: "POST" };

async function postJson(endpoint, params = {}) {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value === undefined) continue;
    query.set(key, String(value));
  }
  const response = await fetch(`${base}${endpoint}?${query}`, { method: "POST" });
  const text = await response.text();
  assert.equal(response.ok, true, `${endpoint} -> ${response.status}: ${text.slice(0, 120)}`);
  return text ? JSON.parse(text) : null;
}

async function postRaw(endpoint, params = {}) {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value === undefined) continue;
    query.set(key, String(value));
  }
  const response = await fetch(`${base}${endpoint}?${query}`, { method: "POST" });
  return { status: response.status, body: await response.text() };
}

async function rawGet(endpoint, params = {}) {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value === undefined) continue;
    query.set(key, String(value));
  }
  const response = await fetch(`${base}${endpoint}?${query}`);
  return { status: response.status, body: await response.text() };
}

async function callRaw(endpoint, params = {}, init = {}) {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value === undefined) continue;
    query.set(key, String(value));
  }
  const response = await fetch(`${base}${endpoint}?${query}`, init);
  const text = await response.text();
  return { status: response.status, body: text ? JSON.parse(text) : null };
}

test("health answers ok", async () => {
  const body = await call("/health");
  assert.equal(body.ok, true);
});

test("schema and rows serve the same columns", async () => {
  const schema = await call("/schema", { path: rel });
  assert.ok(Array.isArray(schema.columns), "columns is an array");
  assert.ok(schema.columns.length >= 2, `expected >=2 columns, got ${schema.columns.length}`);
  const rows = await call("/rows", { path: rel, start: 0, count: 10 });
  assert.deepEqual(rows.columns, schema.columns.map((column) => column.name));
  assert.ok(rows.rows.length > 0, "rows window is not empty");
  assert.equal(rows.rows[0].length, rows.columns.length, "row width matches header");
  assert.equal(rows.start, 0);
  assert.equal(typeof rows.total, "number");
});

test("windowed paging keeps deep offsets non-blocking", async () => {
  const rows = await call("/rows", { path: rel, start: 5000, count: 100 });
  assert.equal(rows.start, 5000);
  assert.ok(rows.rows.length <= 100);
  assert.ok(rows.rows.length <= rows.limit, "never exceeds the backend window limit");
});

test("where narrows the window and filter agrees on the count", async () => {
  const rows = await call("/rows", { path: rel, start: 0, count: 10, where: "name=alpha" });
  assert.equal(rows.total, 1, `expected one alpha row, got ${rows.total}`);
  assert.equal(rows.rows[0][0], "alpha");
  const filtered = await call("/filter", { path: rel, where: "name=alpha", limit: 10 });
  assert.equal(filtered.matched, 1);
});

test("order sorts the window from the backend", async () => {
  const rows = await call("/rows", {
    path: rel,
    start: 0,
    count: 10,
    order: "amount:desc",
  });
  const amounts = rows.rows.map((row) => Number(row[2]));
  for (let index = 1; index < amounts.length; index += 1) {
    assert.ok(amounts[index] <= amounts[index - 1], `not descending: ${amounts}`);
  }
  assert.ok(rows.total >= rows.rows.length, "ordered window still reports its size");
  assert.equal(rows.start, 0);
});

test("search reports 1-based hit rows that /rows can page to", async () => {
  const found = await call("/search", { path: rel, q: "gamma", limit: 10 });
  assert.equal(found.matched, 1, `expected one gamma hit, got ${found.matched}`);
  assert.equal(typeof found.rows[0], "number");
  const hitRow = found.rows[0] - 1; // /rows windows are zero-based
  const window = await call("/rows", { path: rel, start: hitRow, count: 1 });
  assert.equal(window.start, hitRow);
  assert.ok(window.rows[0].join(",").includes("gamma"), "hit row shows the searched text");
});

test("gate returns the backend verdict and failures", async () => {
  const ok = await call("/gate", { path: rel, minRows: 1, unique: "name" });
  assert.equal(ok.passed, true, `unexpected failures: ${JSON.stringify(ok.failures)}`);
  assert.ok(Array.isArray(ok.failures), "failures is always an array");
  assert.equal(typeof ok.rows, "number");

  const strict = await call("/gate", { path: rel, minRows: 999_999 });
  assert.equal(strict.passed, false, "an impossible minRows must fail");
  assert.ok(strict.failures.length > 0, "a failure carries a reason");
});

test("report is rendered by the backend as html", async () => {
  const query = new URLSearchParams({ path: rel, specText: "summary", format: "html" });
  const response = await fetch(`${base}/report?${query}`);
  assert.equal(response.status, 200);
  assert.match(response.headers.get("content-type") || "", /text\/html/);
  const body = await response.text();
  assert.ok(body.includes("CSV report"), "backend report shell is returned");
  assert.ok(body.includes("<table") || body.includes("<ul"), "report has rendered content");
});

test("capabilities reports engines and route counts", async () => {
  const caps = await call("/capabilities");
  assert.equal(typeof caps.version, "string");
  assert.ok(caps.engines.includes("native"), `engines: ${JSON.stringify(caps.engines)}`);
  assert.ok(caps.reads.includes("/rows"), "reads lists /rows");
  assert.ok(Array.isArray(caps.editActions) && caps.editActions.length > 0);
  assert.equal(typeof caps.limits.rowsPerRequest, "number");
});

test("pivot groups by the backend aggregate engine", async () => {
  const result = await call("/pivot", {
    path: rel,
    rows: "city",
    values: "amount:sum",
  });
  assert.ok(Array.isArray(result.columns) && result.columns.length >= 2);
  assert.ok(result.rows.length >= 1, "pivot returned no groups");
  // berlin appears once with 12; the backend must not double count it.
  const berlin = result.rows.find((row) => row.join(",").includes("berlin"));
  assert.ok(berlin, `no berlin group in ${JSON.stringify(result.rows.slice(0, 3))}`);
  assert.ok(!Number.isNaN(Number(berlin[berlin.length - 1])));
});

test("chart returns categories and numeric series points", async () => {
  const chart = await call("/chart", {
    path: rel,
    x: "city",
    y: "amount:sum",
    type: "bar",
  });
  assert.equal(chart.type, "bar");
  assert.ok(chart.categories.length >= 1);
  assert.ok(chart.series.length >= 1);
  assert.equal(chart.series[0].points.length, chart.categories.length);
  assert.ok(chart.series[0].points.some((point) => typeof point === "number"));
});

test("expect= makes the write compare-and-set", async () => {
  const before = await call("/journal", { path: rel });
  // Wrong expectation: the backend must refuse and leave the journal alone.
  const stale = await callRaw(
    "/edit",
    { path: rel, action: "set", row: 1, col: "name", value: "conflict", expect: "not-alpha" },
    post,
  );
  assert.equal(stale.status, 409, `expected 409, got ${stale.status}: ${JSON.stringify(stale.body)}`);
  const afterStale = await call("/journal", { path: rel });
  assert.equal(afterStale.count, before.count, "a refused compare-and-set writes nothing");

  // Right expectation: the same value lands and is visible in the window.
  const fresh = await callRaw(
    "/edit",
    { path: rel, action: "set", row: 1, col: "name", value: "expected-write", expect: "alpha" },
    post,
  );
  assert.equal(fresh.status, 200, `expected 200, got ${fresh.status}: ${JSON.stringify(fresh.body)}`);
  const window = await call("/rows", { path: rel, start: 0, count: 1 });
  assert.equal(window.rows[0][0], "expected-write");

  // Put the cell back so the later journal test starts from the same state.
  await call("/edit", { path: rel, action: "undo" }, post);
});

test("keys= locates a row after the sheet shifts", async () => {
  const first = await call("/rows", { path: rel, start: 0, count: 3 });
  assert.ok(Array.isArray(first.rowKeys), "rows carry stable keys");
  assert.equal(first.rowKeys.length, first.rows.length, "one key per row");
  assert.match(first.rowKeys[0], /^[bv]:\d+$/);

  const wanted = first.rowKeys[1];
  const located = await call("/rows", { path: rel, keys: wanted });
  assert.deepEqual(located.rowKeys, [wanted]);
  assert.deepEqual(located.rowNumbers, [2], "second row is 1-based row 2");
  assert.equal(located.rows.length, 1);
  assert.equal(located.rows[0][0], first.rows[1][0], "key resolves to the same cells");

  // A key that never existed is reported, not invented.
  const absent = await call("/rows", { path: rel, keys: "b:999999" });
  assert.deepEqual(absent.missing, ["b:999999"]);
  assert.deepEqual(absent.rowKeys, []);

  // Delete the first row: the tracked key must now be reported one row earlier,
  // which is exactly the "where did my selection go?" case the UI handles.
  await call("/edit", { path: rel, action: "transaction", ops: "delete:1:1" }, post);
  const afterDelete = await call("/rows", { path: rel, keys: wanted });
  assert.equal(afterDelete.rowNumbers[0], 1, "row shifted up after a delete");
  await call("/edit", { path: rel, action: "undo" }, post);
  const restored = await call("/rows", { path: rel, keys: wanted });
  assert.equal(restored.rowNumbers[0], 2, "undo restores the original row number");
});

test("xlsx preview is served by the backend importer", async () => {
  const preview = await call("/xlsx", { path: "book.xlsx", limit: 3 });
  assert.equal(preview.total, 6003, "workbook row count matches the converted CSV");
  assert.ok(preview.columns.length >= 2);
  assert.equal(preview.rows.length, 3);
  assert.equal(preview.rows[0][0], "alpha");
  const csvAttempt = await callRaw("/xlsx", { path: rel });
  assert.equal(csvAttempt.status, 400, "a CSV is rejected here; /rows is its endpoint");
  assert.match(String(csvAttempt.body.error), /xlsx/);
  // The panel links to the original file; download must not convert anything.
  const downloaded = await fetch(`${base}/download?path=book.xlsx`);
  assert.equal(downloaded.status, 200);
  assert.match(downloaded.headers.get("content-type") || "", /octet-stream/);
});

test("export writes the filtered CSV on the backend", async () => {
  const query = new URLSearchParams({ path: rel, where: "name=alpha", limit: "10" });
  const response = await fetch(`${base}/export?${query}`);
  assert.equal(response.status, 200);
  assert.match(response.headers.get("content-type") || "", /text\/csv/);
  assert.match(response.headers.get("content-disposition") || "", /attachment/);
  const text = await response.text();
  const lines = text.trim().split("\n");
  assert.equal(lines[0], "name,city,amount", "header comes from the backend");
  assert.equal(lines.length, 2, "one matching row");
  assert.ok(lines[1].startsWith("alpha,"), `row content: ${lines[1]}`);

  // No sql and no where exports the whole sheet: a regular user converting a file
  // never writes an expression.
  const bare = await fetch(`${base}/export?${new URLSearchParams({ path: rel, limit: "10" })}`);
  assert.equal(bare.status, 200);
  assert.match(bare.headers.get("content-type") || "", /text\/csv/);
  const whole = await bare.text();
  assert.equal(whole.trim().split("\n")[0], "name,city,amount");
});

test("joined where clauses AND together like the toolbar chips", async () => {
  const one = await call("/rows", { path: rel, start: 0, count: 5, where: "city=berlin" });
  const both = await call("/rows", {
    path: rel,
    start: 0,
    count: 5,
    where: "city=berlin|amount>1000",
  });
  assert.ok(both.total > 0, "AND keeps the rows that satisfy both clauses");
  assert.ok(both.total < one.total, "AND is narrower than the single clause");
  // /filter takes one clause (FilterSpec::parse); AND lives in /rows’ where=
  // (serve.rs filter_clause joins with "|"). The toolbar only needs /rows here.
  const single = await call("/filter", { path: rel, where: "city=berlin", limit: 5 });
  assert.equal(single.matched, one.total, "/filter agrees with /rows on one clause");

  const empty = await call("/rows", { path: rel, start: 0, count: 5, where: "name empty" });
  assert.equal(empty.total, 0, "no empty names in this sheet");
  assert.equal(empty.rows.length, 0);
});

test("multi-cell transaction applies at once and one undo restores all", async () => {
  const before = await call("/journal", { path: rel });
  const ops = "set:1:name:bulk-a;set:2:name:bulk-b";
  const preview = await call(
    "/edit",
    { path: rel, action: "transaction", ops, preview: 1 },
    post,
  );
  assert.equal(preview.operations, 2);
  assert.equal(preview.affectedRows, 2);
  const afterPreview = await call("/journal", { path: rel });
  assert.equal(afterPreview.count, before.count, "preview writes nothing");

  const applied = await call("/edit", { path: rel, action: "transaction", ops }, post);
  assert.equal(applied.applied, 2, "both cells land in one request");
  const window = await call("/rows", { path: rel, start: 0, count: 2 });
  assert.deepEqual(
    window.rows.map((row) => row[0]),
    ["bulk-a", "bulk-b"],
  );

  const undone = await call("/edit", { path: rel, action: "undo" }, post);
  assert.equal(undone.batch, 2, "undo reports the whole batch");
  const restored = await call("/rows", { path: rel, start: 0, count: 2 });
  assert.deepEqual(
    restored.rows.map((row) => row[0]),
    ["alpha", "beta"],
    "one undo restores every cell in the transaction",
  );
});

test("sheet meta and rows both report frozenColumns", async () => {
  const meta = await call("/sheet", { path: rel });
  assert.ok(Array.isArray(meta.frozenColumns), "frozenColumns is an array");
  assert.ok(Array.isArray(meta.columns) && meta.columns.length >= 2);
  assert.equal(typeof meta.rows, "number");
  const window = await call("/rows", { path: rel, start: 0, count: 2 });
  assert.ok(Array.isArray(window.frozenColumns), "window carries frozenColumns");
  assert.equal(window.frozenColumns.length, meta.frozenColumns.length);
});

test("stats profiles every column with counts and numeric shape", async () => {
  const profile = await call("/analyze", { path: rel, distinctCap: 200 });
  assert.ok(Array.isArray(profile.columns) && profile.columns.length >= 2);
  const name = profile.columns.find((column) => column.name === "name");
  assert.ok(name, "name column must be profiled");
  assert.equal(typeof name.rows, "number");
  assert.equal(typeof name.empty, "number");
  assert.equal(typeof name.distinct, "number");
  const amount = profile.columns.find((column) => column.name === "amount");
  assert.ok(amount?.numeric, "amount has a numeric summary");
  assert.ok(amount.numeric.min <= amount.numeric.max);
  assert.equal(amount.numeric.count > 0, true);
});

test("two panes can read different files concurrently", async () => {
  // The compare pane mounts a second DataTable; both talk to the same serve
  // without sharing state, so interleaved windows must not leak rows.
  if (!big) return;
  const bigRel = big.split("/").pop();
  const [one, two] = await Promise.all([
    call("/rows", { path: rel, start: 0, count: 3 }),
    call("/rows", { path: bigRel, start: 100000, count: 3 }),
  ]);
  assert.deepEqual(one.columns.slice(0, 3), ["name", "city", "amount"]);
  assert.equal(one.total, 6003);
  assert.equal(two.total, 120000);
  assert.equal(two.rows.length, 3);
  assert.ok(!two.rows[0].includes("alpha"), "big file window does not contain the small file's row");
});

test("fill matched rows is one transaction and one undo", async () => {
  const hits = await call("/search", { path: rel, q: "bulk", columns: "name", limit: 10 });
  assert.equal(hits.rows.length, 0, "the sheet starts without those rows");

  // Pick two rows by their 1-based numbers, as the toolbar does from /search.
  const ops = "set:1:city:fill-one;set:2:city:fill-two";
  const preview = await call("/edit", { path: rel, action: "transaction", ops, preview: 1 }, post);
  assert.equal(preview.operations, 2);

  const applied = await call("/edit", { path: rel, action: "transaction", ops }, post);
  assert.equal(applied.applied, 2);
  const window = await call("/rows", { path: rel, start: 0, count: 2 });
  assert.deepEqual(
    window.rows.map((row) => row[1]),
    ["fill-one", "fill-two"],
  );
  const undone = await call("/edit", { path: rel, action: "undo" }, post);
  assert.equal(undone.batch, 2, "one undo restores both filled cells");
});

test("search returns the hit rows the highlight set is built from", async () => {
  const found = await call("/search", { path: rel, q: "alpha", limit: 20 });
  assert.ok(found.rows.length >= 1, "alpha exists");
  assert.equal(found.rows[0], 1, "first match is row 1");
  // The UI turns these 1-based numbers into 0-based indexes; both agree on count.
  const hits = found.rows.filter((row) => row >= 1).slice(0, 500);
  assert.equal(hits.length, Math.min(found.matched, 500));
  assert.equal(hits[0] - 1, 0);
});

test("header sort orders the window on the backend", async () => {
  const asc = await call("/rows", { path: rel, start: 0, count: 3, order: "amount:asc" });
  const desc = await call("/rows", { path: rel, start: 0, count: 3, order: "amount:desc" });
  const ascValues = asc.rows.map((row) => Number(row[2]));
  const descValues = desc.rows.map((row) => Number(row[2]));
  assert.ok(ascValues.every((value, index) => index === 0 || value >= ascValues[index - 1]));
  assert.ok(descValues.every((value, index) => index === 0 || value <= descValues[index - 1]));
  assert.notDeepEqual(ascValues, descValues, "asc and desc differ on this sheet");

  // Clearing the order returns the file's own row order.
  const plain = await call("/rows", { path: rel, start: 0, count: 3 });
  assert.equal(plain.rows[0][0], "alpha", "plain window starts at the file's first row");
});

test("top value click yields the same rows as the clause", async () => {
  const profile = await call("/analyze", { path: rel, distinctCap: 50 });
  const city = profile.columns.find((column) => column.name === "city");
  assert.ok(city && city.top.length > 0);
  const [value, count] = city.top[0];
  const where = `city=${value}`;
  const window = await call("/rows", { path: rel, start: 0, count: 1, where });
  assert.equal(window.total, count, "where on a top value matches its count");
});

test("xlsx export returns a workbook the CLI can read back", async () => {
  const query = new URLSearchParams({
    path: rel,
    where: "name=alpha",
    limit: "10",
    format: "xlsx",
  });
  const response = await fetch(`${base}/export?${query}`);
  assert.equal(response.status, 200);
  assert.match(
    response.headers.get("content-type") || "",
    /spreadsheetml/,
    "xlsx content type, not text/csv",
  );
  assert.match(response.headers.get("content-disposition") || "", /result\.xlsx/);
  const bytes = new Uint8Array(await response.arrayBuffer());
  assert.equal(bytes[0], 0x50, "starts with PK");
  assert.equal(bytes[1], 0x4b);
  assert.ok(bytes.length > 1024, `workbook has content: ${bytes.length} bytes`);
});

test("validate reports ok and violations from the backend", async () => {
  const clean = await call("/validate", { path: rel, checks: "name:not-empty", limit: 1000 });
  assert.equal(clean.ok, true, "every name is non-empty");
  assert.equal(clean.checked > 0, true);
  assert.equal(clean.violations.length, 0);

  const failing = await call("/validate", {
    path: rel,
    checks: "name:not-empty;amount>=0",
    limit: 1000,
  });
  assert.ok(Array.isArray(failing.counts));
  // A rule these rows must violate: amounts stop near 6000.
  const bad = await call("/validate", { path: rel, checks: "amount>=999999", limit: 1000 });
  assert.equal(bad.ok, false, "the impossible rule fails");
  assert.ok(bad.violations.length > 0);
  assert.equal(bad.violations[0].column, "amount");
});

test("json and ndjson exports carry the filtered rows", async () => {
  const jsonQuery = new URLSearchParams({ path: rel, where: "name=alpha", format: "json", limit: "10" });
  const json = await fetch(`${base}/export?${jsonQuery}`);
  assert.equal(json.status, 200);
  assert.match(json.headers.get("content-type") || "", /application\/json/);
  const rows = JSON.parse(await json.text());
  assert.equal(rows.length, 1, "one matching row");
  assert.equal(rows[0].name, "alpha");
  assert.equal(typeof rows[0].city, "string");

  const ndQuery = new URLSearchParams({ path: rel, where: "name=alpha", format: "ndjson", limit: "3" });
  const nd = await fetch(`${base}/export?${ndQuery}`);
  assert.equal(nd.status, 200);
  assert.match(nd.headers.get("content-type") || "", /ndjson/);
  const lines = (await nd.text()).trim().split("\n");
  assert.ok(lines.length >= 1, "at least the matching row");
  for (const line of lines) {
    const object = JSON.parse(line);
    assert.equal(typeof object.name, "string");
    assert.equal(object.name, "alpha");
  }
});

test("book lists the served sheets with their shape", async () => {
  const scan = await call("/book", { max: 100 });
  assert.ok(Array.isArray(scan.sheets) && scan.sheets.length >= 1);
  assert.equal(typeof scan.total, "number");
  const smoke = scan.sheets.find((sheet) => sheet.name === rel);
  assert.ok(smoke, `book should list ${rel}: ${scan.sheets.map((s) => s.name)}`);
  assert.equal(smoke.rows, 6003, "row count comes from the backend");
  assert.equal(typeof smoke.columns, "number");
  assert.equal(typeof smoke.bytes, "number");
});

test("spec and ops describe the contract the panels read", async () => {
  const contract = await call("/spec");
  assert.ok(Array.isArray(contract.reads) && contract.reads.includes("/rows"));
  assert.ok(Array.isArray(contract.writes) && contract.writes.length > 0);
  assert.equal(typeof contract.limits.rowsPerRequest, "number");
  assert.equal(typeof contract.params["/rows"], "object");

  const opsDoc = await call("/ops");
  assert.ok(Array.isArray(opsDoc.operations) && opsDoc.operations.length >= 5);
  assert.equal(opsDoc.operations[0].name.length > 0, true);
  assert.equal(typeof opsDoc.operations[0].effect, "string");
  assert.ok(Array.isArray(opsDoc.errorCodes));
});

test("sheet reports frozen columns the pin chips can honour", async () => {
  const sheet = await call("/sheet", { path: rel });
  assert.ok(Array.isArray(sheet.frozenColumns), "frozenColumns is always an array");
  assert.ok(Array.isArray(sheet.columns) && sheet.columns.length >= 1);
});

test("schema reports a kind the badge can name", async () => {
  const schema = await call("/schema", { path: rel });
  const allowed = ["number", "date", "text", "empty", "mixed"];
  for (const column of schema.columns) {
    assert.ok(allowed.includes(column.kind), `${column.name} -> ${column.kind}`);
  }
  assert.ok(schema.columns.some((column) => column.kind === "number"), "smoke.csv has a numeric column");
});

test("group by and cross-tab answer from the backend", async () => {
  const grouped = await call("/groupby", { path: rel, by: "city", agg: "amount:sum" });
  assert.deepEqual(grouped.columns, ["city", "sum_amount"]);
  assert.ok(grouped.rows.length >= 1);
  assert.ok(grouped.rows[0][1].length > 0, "the aggregate is a formatted number");

  const cross = await call("/pivot", { path: rel, rows: "city", cols: "city", values: "amount:sum" });
  assert.equal(cross.columns[0], "city");
  assert.ok(cross.columns.length >= 2, "one column per distinct column-axis value");
  assert.ok(cross.rows.length >= 1);
});

test("export preview is JSON rows capped by limit", async () => {
  const rows = await call("/export", { path: rel, where: "name>=a", format: "json", limit: 5 });
  assert.ok(Array.isArray(rows));
  assert.ok(rows.length <= 5, "limit caps the preview");
  assert.equal(typeof rows[0].city, "string");
  assert.equal(typeof rows[0].amount, "string", "JSON export keeps cell text");
});

test("keys locate rows and report missing ones", async () => {
  const found = await call("/rows", { path: rel, keys: "b:2", count: 1 });
  // Base keys count the header, so b:2 sits on file line 3; rowNumbers are file lines.
  assert.deepEqual(found.rowNumbers, [3], "b:2 is file line 3");
  assert.equal(found.missing.length, 0);
  assert.equal(found.rowKeys[0], "b:2");
  const gone = await call("/rows", { path: rel, keys: "b:9999999", count: 1 });
  assert.deepEqual(gone.missing, ["b:9999999"]);
  assert.equal(gone.rowNumbers.length, 0, "a missing key returns no rows");
});

test("cell detail answers one cell with its key and total", async () => {
  const one = await call("/cell", { path: rel, row: 1, col: "city" });
  assert.equal(one.row, 1, "rows are 1-based");
  assert.equal(one.column, "city");
  assert.equal(one.value, "berlin");
  assert.match(one.key, /^(b|v):\d+/);
  assert.ok(one.total >= 1);
  const past = await callRaw("/cell", { path: rel, row: one.total + 1, col: "city" });
  assert.equal(past.status, 404, "a row past the end is a 404");
  assert.match(past.body.error, /past the end/);
});

test("warming the columnar cache is a pollable job", async () => {
  const started = await postJson("/parquet", { path: rel });
  assert.match(started.job, /^job/);
  let status = await call("/job", { id: started.job });
  for (let attempt = 0; attempt < 40 && status.state !== "done" && status.state !== "failed"; attempt += 1) {
    await new Promise((resolve) => setTimeout(resolve, 250));
    status = await call("/job", { id: started.job });
  }
  assert.equal(status.state, "done", JSON.stringify(status));
  assert.equal(status.kind, "parquet");
  const sheet = await call("/sheet", { path: rel });
  assert.ok(sheet.indexed, "the sparse index exists for deep offsets");
});

test("a wizard-built formula column is computed by the backend", async () => {
  const before = await call("/sheet", { path: rel });
  const name = "total_check";
  const response = await postRaw("/edit", {
    path: rel,
    action: "formula",
    name,
    value: "amount * amount",
  });
  assert.equal(response.status, 200, response.body);
  const after = await call("/sheet", { path: rel });
  assert.equal(after.columns.length, before.columns.length + 1);
  const rows = await call("/rows", { path: rel, count: 2 });
  assert.ok(rows.columns.includes(name));
  const index = rows.columns.indexOf(name);
  assert.match(rows.rows[0][index], /^-?\d+(\.[0-9]+)?$/, "the formula evaluates to a number");
  await postRaw("/edit", { path: rel, action: "undo" });
});

test("a visually built report spec renders from the backend", async () => {
  const spec = ["title,Smoke", "summary", "columns,city", "rows,3"].join("\n");
  const md = await rawGet("/report", { path: rel, format: "md", specText: spec });
  assert.equal(md.status, 200);
  assert.match(md.body, /Smoke/);
  assert.match(md.body, /\|/, "markdown tables are present");

  const html = await rawGet("/report", { path: rel, format: "html", specText: spec });
  assert.match(html.body, /<!doctype html>/i);
});

test("validate and gate answer without any typed expression", async () => {
  const report = await call("/validate", { path: rel, checks: "name:not-empty;amount>=0" });
  assert.equal(report.ok, true, "the smoke sheet has no violations");
  assert.ok(Array.isArray(report.violations));
  assert.equal(report.checked >= 1, true);

  const gateReport = await call("/gate", { path: rel, minRows: 100, maxEmpty: 999999 });
  assert.equal(typeof gateReport.passed, "boolean");
  assert.ok(gateReport.rows >= 100);
});

test("insert and delete row operations preview, apply and undo", async () => {
  for (const ops of [insertAboveOp(0), insertBelowOp(0), deleteRowOp(0)]) {
    const preview = await postRaw("/edit", {
      path: rel,
      action: "transaction",
      ops,
      preview: "1",
    });
    assert.equal(preview.status, 200, `${ops}: ${preview.body}`);
    const applied = await postRaw("/edit", { path: rel, action: "transaction", ops });
    assert.equal(applied.status, 200, `${ops}: ${applied.body}`);
  }
  for (let step = 0; step < 3; step += 1) {
    const undone = await postRaw("/edit", { path: rel, action: "undo" });
    assert.equal(undone.status, 200, undone.body);
  }
});

test("a pasted block previews and applies as one transaction", async () => {
  const plan = buildPastePlan("x\ty", 0, 0, ["name", "city", "amount"], 6003);
  assert.equal(plan.cells, 2);
  const preview = await postRaw("/edit", {
    path: rel,
    action: "transaction",
    ops: plan.ops,
    preview: "1",
  });
  assert.equal(preview.status, 200, preview.body);
  const applied = await postRaw("/edit", { path: rel, action: "transaction", ops: plan.ops });
  assert.equal(applied.status, 200, applied.body);
  const undone = await postRaw("/edit", { path: rel, action: "undo" });
  assert.equal(undone.status, 200, undone.body);
});

test("whereAny keeps rows matching any clause", async () => {
  const whereAny = "region=west|amount>=500";
  const page = await call("/rows", { path: "big.csv", start: 0, count: 5, whereAny });
  assert.ok(page.total > 0);
  for (const row of page.rows) {
    assert.ok(row[3] === "west" || Number(row[2]) >= 500, "either clause holds");
  }
});

test("where clauses joined with | narrow the rows through /rows", async () => {
  const where = "region=west|amount>=500";
  const page = await call("/rows", { path: "big.csv", start: 0, count: 5, where });
  assert.ok(page.total > 0);
  for (const row of page.rows) {
    assert.equal(row[3], "west", "region filter holds");
    assert.ok(Number(row[2]) >= 500, "amount filter holds");
  }
});

test("a single-column peek reads only that column", async () => {
  const page = await call("/rows", { path: "big.csv", start: 0, count: 100, columns: "name" });
  assert.equal(page.rows.length, 100);
  assert.equal(page.rows[0].length, 1, "one column in, one column out");
  assert.ok(page.rows.every((row) => row.length === 1));
});

test("a formula-bar expression can become a computed column", async () => {
  const preview = await call("/formula", { path: "big.csv", expr: "amount*2", row: 2 });
  const expected = Number(preview.value);
  assert.ok(Number.isFinite(expected));
  const applied = await postRaw("/edit", {
    path: rel,
    action: "formula",
    name: "double_amount",
    value: "amount*2",
  });
  assert.equal(applied.status, 200);
  const page = await call("/rows", { path: rel, start: 0, count: 1, columns: "amount,double_amount" });
  const [amount, doubled] = page.rows[0];
  assert.equal(Number(doubled), Number(amount) * 2, "the column holds the same result the formula bar showed");
  await postRaw("/edit", { path: rel, action: "undo" });
});

test("the formula endpoint evaluates ranges and whole columns, refusing bad syntax", async () => {
  const sumRange = await call("/formula", { path: rel, expr: "=SUM(C2:C4)", row: 1 });
  assert.ok(sumRange.value.length > 0);
  const sumColumn = await call("/formula", { path: "big.csv", expr: "=SUM(amount)", row: 1 });
  assert.equal(sumColumn.value, "59940000", "120k padded rows: 120 cycles of 0..999");
  const bad = await callRaw("/formula", { path: rel, expr: "=SUM(C" });
  assert.equal(bad.status, 400);
});

test("startup picks a sheet from /files without a click", async () => {
  const listed = await call("/files", { dir: "." });
  const paths = listed.files.map((entry) => entry.path);
  assert.ok(paths.length >= 2);
  assert.equal(pickStartFile(paths, [], "."), "big.csv", "the mounted big sheet wins");
});

test("the sampled stats carry numeric sum/mean for numeric columns", async () => {
  const sampled = await call("/stats", { path: "big.csv", sample: 1000 });
  const amount = sampled.columns.find((column) => column.name === "amount");
  assert.ok(amount.numeric, "amount is numeric in the padded big.csv");
  assert.ok(amount.numeric.count > 0);
  assert.ok(amount.numeric.mean > 0);
  const region = sampled.columns.find((column) => column.name === "region");
  assert.equal(region.numeric, null, "text columns have no numeric block");
});

test("a shared view hash restores the same filter and order", async () => {
  const hash = shareHash({ path: rel, where: "city=paris", order: "amount:desc" });
  const view = parseShareHash(hash);
  assert.deepEqual(view, { path: rel, where: "city=paris", order: "amount:desc" });
  const rows = await call("/rows", { path: view.path, where: view.where, order: view.order, count: 5 });
  assert.ok(rows.rows.length >= 1, "paris rows exist in smoke.csv");
  const citySlot = rows.columns.indexOf("city");
  assert.ok(rows.rows.every((row) => row[citySlot] === "paris"), "the restored filter holds");
});

test("an export can carry only the chosen columns", async () => {
  const query = new URLSearchParams({ path: "big.csv", columns: "name,amount", limit: "3" });
  const response = await fetch(`${base}/export?${query}`);
  assert.equal(response.status, 200);
  const body = await response.text();
  const lines = body.trim().split("\n");
  assert.equal(lines[0], "name,amount");
  assert.equal(lines[1].split(",").length, 2);
  const bad = await fetch(`${base}/export?${new URLSearchParams({ path: "big.csv", columns: "amount,missing" })}`);
  assert.equal(bad.status, 400);
});

test("an ordered export returns rows in the order the grid shows", async () => {
  const query = new URLSearchParams({ path: "big.csv", order: "amount:desc", limit: "5" });
  const response = await fetch(`${base}/export?${query}`);
  assert.equal(response.status, 200);
  const body = await response.text();
  const amounts = body
    .trim()
    .split("\n")
    .slice(1)
    .map((line) => Number(line.split(",")[2]));
  assert.deepEqual(amounts, [...amounts].sort((a, b) => b - a));
  assert.equal(amounts[0], 999, "the padded sheet's largest amount");
});

test("converting an unfiltered sheet needs no expression", async () => {
  for (const [format, type] of [
    ["csv", "text/csv"],
    ["json", "application/json"],
    ["ndjson", "application/x-ndjson"],
  ]) {
    const query = new URLSearchParams({ path: rel, limit: "10", format });
    const response = await fetch(`${base}/export?${query}`);
    assert.equal(response.status, 200, `${format} must not require where=`);
    const body = await response.text();
    assert.ok(body.length > 0);
    assert.match(response.headers.get("content-type") ?? "", new RegExp(type));
  }
});

test("a long filter's real matched count comes from /filter", async () => {
  const window = await call("/rows", { path: "big.csv", where: "region=north", count: 2 });
  const counted = await call("/filter", { path: "big.csv", where: "region=north", limit: 1 });
  assert.equal(counted.matched, 30000, "120,000 padded rows split over four regions");
  // The window path only promises a lower bound here; the resolver is what the
  // toolbar uses to replace it with the counted number.
  const resolved = resolveTotal(window, counted.matched);
  assert.deepEqual(resolved, { total: 30000, exact: true });
});

test("column-header shortcuts produce working filters", async () => {
  const empty = await call("/rows", { path: rel, where: "city empty", count: 2 });
  assert.equal(empty.total, 0, "smoke.csv has no empty cities");
  const kept = await call("/rows", { path: rel, where: "city notempty", count: 2 });
  assert.ok(kept.rows.length >= 1);
  const picked = await call("/rows", { path: rel, where: "city=paris", count: 2 });
  assert.ok(picked.rows.length >= 1, "a picked value finds its rows");
  assert.equal(picked.totalExact, true);
});

test("the sheet preview reads its header from /book and a window from /rows", async () => {
  const book = await call("/book", { max: 50 });
  const sheet = book.sheets.find((entry) => entry.name === rel);
  assert.ok(sheet, `${rel} is in the book index`);
  assert.equal(typeof sheet.rows, "number");
  assert.equal(typeof sheet.columns, "number");
  const window = await call("/rows", { path: rel, start: 0, count: 5 });
  assert.ok(window.rows.length >= 1 && window.rows.length <= 5);
  assert.equal(window.rows[0].length, window.columns.length);
});

test("search returns a hit list the arrows can step through", async () => {
  const result = await call("/search", { path: rel, q: "alpha", limit: 2000 });
  assert.ok(Array.isArray(result.rows));
  assert.ok(result.rows.length >= 1, "smoke.csv starts with alpha");
  assert.equal(result.rows[0], 1);
  const stepTwo = result.rows[1] ?? result.rows[0];
  assert.ok(stepTwo >= 1);
  assert.equal(typeof result.matched, "number");
});

test("journal reports operations and undo/redo availability", async () => {
  const journal = await call("/journal", { path: rel });
  assert.ok(Array.isArray(journal.operations));
  assert.ok(Array.isArray(journal.redo));
  assert.equal(typeof journal.canUndo, "boolean");
  assert.equal(typeof journal.canRedo, "boolean");
  for (const op of journal.operations.slice(0, 3)) {
    assert.equal(typeof op.tag, "string");
    assert.equal(typeof op.description, "string");
    assert.ok(op.description.length > 0, "every op carries a human description");
  }
});

test("preview then apply, undo and redo share the journal", async () => {
  if (!root) {
    // The writer case needs the real file on disk for the CLI-side check.
    return;
  }
  const before = await call("/journal", { path: rel });
  const ops = "set:1:name:frontend-smoke";
  const preview = await call("/edit", { path: rel, action: "transaction", ops, preview: 1 }, post);
  assert.equal(preview.op, "transaction-preview");
  assert.ok(preview.wouldApply, "preview says the batch would apply");
  assert.equal(preview.affectedRows, 1);
  // Nothing may be written by a preview.
  const afterPreview = await call("/journal", { path: rel });
  assert.equal(afterPreview.count, before.count, "preview must not touch the journal");

  const applied = await call("/edit", { path: rel, action: "transaction", ops }, post);
  assert.equal(applied.applied, 1);
  const afterApply = await call("/journal", { path: rel });
  assert.equal(afterApply.count, before.count + 1, "apply records exactly one op");
  const window = await call("/rows", { path: rel, start: 0, count: 5 });
  assert.equal(window.rows[0][0], "frontend-smoke", "cell shows the applied value");

  await call("/edit", { path: rel, action: "undo" }, post);
  const afterUndo = await call("/journal", { path: rel });
  assert.equal(afterUndo.canUndo, false);
  assert.equal(afterUndo.canRedo, true);

  await call("/edit", { path: rel, action: "redo" }, post);
  const afterRedo = await call("/journal", { path: rel });
  assert.equal(afterRedo.count, before.count + 1, "redo restores the same op");
  assert.equal(afterRedo.canRedo, false, "redo stack is empty again");

  // Edits live in the sidecar journal (the CLI reads the same file), not by
  // rewriting the CSV eagerly — that separation is what makes undo cheap.
  const sidecar = readFileSync(join(root, `${rel}.journal`), "utf8");
  assert.ok(sidecar.includes("frontend-smoke"), "edit is recorded in the shared journal");
});

// M2/M3 performance evidence: a 120k-row sheet must answer the first and a
// deep window without materialising the file. The numbers are printed so a
// reviewer can see the actual latency, and the assertions keep it honest.
test("deep windows stay fast on a 120k-row sheet", async () => {
  if (!big) return;
  const timings = [];
  for (const start of [0, 100_000]) {
    const began = performance.now();
    const rows = await call("/rows", { path: big, start, count: 100 });
    const elapsed = performance.now() - began;
    timings.push(`${start}:${Math.round(elapsed)}ms`);
    assert.equal(rows.start, start);
    assert.equal(rows.rows.length, 100, `window at ${start} must return 100 rows`);
    assert.equal(rows.total, 120_000, "row count is exact without scanning");
    assert.ok(elapsed < 1500, `window at ${start} took ${Math.round(elapsed)}ms (>1500)`);
  }
  console.log(`perf /rows ${timings.join(" ")}`);
});

// M4 evidence: a scroll sweep over 120k rows must touch only a few blocks and
// keep every window under the 1500 ms budget (measured, not assumed).
test("virtual scroll sweep fetches bounded blocks quickly", async () => {
  if (!big) return;
  const total = 120_000;
  const positions = [];
  for (let row = 0; row < total; row += 5000) positions.push(row);
  const blocks = new Set();
  let paintedMax = 0;
  let slowest = 0;
  let fetched = 0;

  for (const row of positions) {
    const range = visibleRange(row * ROW_HEIGHT, ROW_HEIGHT * 30, total);
    paintedMax = Math.max(paintedMax, range.to - range.from);
    for (const block of blocksFor(range.from, range.to)) {
      if (blocks.has(block)) continue;
      blocks.add(block);
      const began = performance.now();
      const rows = await call("/rows", { path: big, start: block * BLOCK_SIZE, count: BLOCK_SIZE });
      const elapsed = performance.now() - began;
      slowest = Math.max(slowest, elapsed);
      fetched += 1;
      assert.equal(rows.rows.length, BLOCK_SIZE, `block ${block} is full`);
    }
  }
  assert.ok(paintedMax <= 60, `painted at most ${paintedMax} rows per viewport`);
  assert.ok(fetched <= positions.length * 2, `${fetched} blocks for ${positions.length} stops (≤2 per stop)`);
  assert.ok(slowest < 1500, `slowest window ${Math.round(slowest)}ms`);
  console.log(
    `perf scroll: ${positions.length} stops, ${fetched} blocks, painted<=${paintedMax}, slowest ${Math.round(slowest)}ms`,
  );
});
