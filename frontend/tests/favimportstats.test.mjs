// Import stats: added vs skipped counts.
import test from "node:test";
import assert from "node:assert/strict";
import { importStats, importStatsLabel } from "../src/lib/favimportstats.ts";

test("import stats split added and skipped", () => {
  const incoming = [
    { name: "A", path: "orders.csv", clauses: ["city=CDMX"], mode: "all" },
    { name: "B", path: "orders.csv", clauses: ["amount>=1000"], mode: "any" },
    { name: "C", path: "orders.csv", clauses: ["note=x"], mode: "all" },
  ];
  const stats = importStats(incoming, ["A"]);
  assert.deepEqual(stats, { added: 2, skipped: 1 });
  assert.equal(importStatsLabel(stats), "将新增 2 条，跳过 1 条");
});
