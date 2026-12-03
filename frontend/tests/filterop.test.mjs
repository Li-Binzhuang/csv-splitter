// Filter operator memory: parse, remember, fallback and count.
import test from "node:test";
import assert from "node:assert/strict";
import {
  FILTER_OP_KEY,
  opForColumn,
  opSummary,
  parseFilterOps,
  rememberOp,
  rememberedCount,
} from "../src/lib/filterop.ts";

test("operators are remembered per column with fallback", () => {
  const store = rememberOp(parseFilterOps(null), "amount", ">=");
  assert.equal(opForColumn(store, "amount", [">=", "<="]), ">=");
  assert.equal(opForColumn(store, "city", ["=", "~"]), "=");
  const invalid = rememberOp(store, "city", ">=");
  assert.equal(opForColumn(invalid, "city", ["=", "~"]), "=");
  assert.equal(rememberedCount(store), 1);
  assert.equal(opSummary(store), "已记住 1 列筛选操作");
  assert.equal(parseFilterOps("junk")["x"], undefined);
  assert.equal(FILTER_OP_KEY, "csvx.filterop.v1");
});
