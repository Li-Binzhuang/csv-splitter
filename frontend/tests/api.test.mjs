// Smoke test for the frontend API contract against a live `csvx serve`.
// Run through scripts/frontend_smoke.sh, which starts the backend and a temp file.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const base = process.env.CSVX_API || "http://127.0.0.1:8765";
const root = process.env.CSVX_ROOT;
const rel = process.env.CSVX_FILE || "smoke.csv";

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
