// Filter export filename includes sheet base and date.
import test from "node:test";
import assert from "node:assert/strict";
import { favExportFilename, hasFavExportName, sheetBase } from "../src/lib/favfilename.ts";

test("filter export name carries sheet and date", () => {
  const now = new Date("2026-12-01T00:00:00Z");
  assert.equal(sheetBase("data/orders.csv"), "orders");
  assert.equal(favExportFilename("data/orders.csv", now), "csvx-filters-orders-2026-12-01.json");
  assert.equal(hasFavExportName(favExportFilename("orders.csv", now)), true);
  assert.equal(hasFavExportName("x.json"), false);
});
