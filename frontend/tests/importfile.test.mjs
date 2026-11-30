// Import: output name, header compatibility, hint and summary.
import test from "node:test";
import assert from "node:assert/strict";
import { headerCheck, importHint, importOutputName, importSummary } from "../src/lib/importfile.ts";

test("names and header checks", () => {
  assert.equal(importOutputName("data/orders.csv"), "orders-imported.csv");
  assert.equal(importOutputName(".hidden.csv"), "hidden-imported.csv");
  assert.deepEqual(headerCheck(["id", "city"], ["id", "city"]), { ok: true, missing: [], extra: [] });
  assert.deepEqual(headerCheck(["id", "city"], ["id"]), { ok: false, missing: ["city"], extra: [] });
  assert.deepEqual(headerCheck(["id"], ["id", "amount"]), { ok: false, missing: [], extra: ["amount"] });
  assert.equal(importHint(["id", "city"], []), "选择一份要导入的 CSV");
  assert.equal(importHint(["id", "city"], ["id"]), "源表缺少列：city");
  assert.equal(importSummary(5, 3, 8), "导入前 5 行 + 源表 3 行 → 8 行");
});
