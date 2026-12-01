// One-click search clearing.
import test from "node:test";
import assert from "node:assert/strict";
import { clearSearchCount, clearSearchLabel } from "../src/lib/favsearchclear.ts";

test("search can be cleared in one click", () => {
  assert.equal(clearSearchLabel(), "清空");
  assert.equal(clearSearchCount(), 1);
});
