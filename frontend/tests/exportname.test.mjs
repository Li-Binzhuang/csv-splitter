// Export name templates: variables, extension and sanitizing.
import test from "node:test";
import assert from "node:assert/strict";
import { DEFAULT_TEMPLATE, resolveTemplate, sanitizeFilename, sheetStem, templatePreview } from "../src/lib/exportname.ts";

test("export name template fills variables and keeps one extension", () => {
  const name = resolveTemplate("{sheet}-{date}-{rows}", {
    sheet: "orders", date: "2026-12-01", time: "08:00:00", rows: 3, ext: "csv",
  });
  assert.equal(name, "orders-2026-12-01-3.csv");
  assert.equal(resolveTemplate("{sheet}.csv", { sheet: "orders", date: "d", time: "t", ext: "csv" }), "orders.csv");
  assert.equal(resolveTemplate("", { sheet: "orders", date: "d", time: "t", ext: "csv" }), "orders.csv");
  assert.equal(sanitizeFilename('a/b:c*?"<>|'), "a-b-c------");
  assert.equal(sheetStem("data/orders.csv"), "orders");
  assert.equal(DEFAULT_TEMPLATE, "{sheet}");
  assert.match(templatePreview("{sheet}", "orders"), /^orders\.csv$/);
});
