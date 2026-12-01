// Filter-favourite deletion confirmation.
import test from "node:test";
import assert from "node:assert/strict";
import { favDeleteCount, favDeletePrompt } from "../src/lib/favdelete.ts";

test("filter favourite delete asks about one item", () => {
  assert.equal(favDeleteCount(), 1);
  assert.match(favDeletePrompt("CDMX 大单"), /不可撤销/);
});
