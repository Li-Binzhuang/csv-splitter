// Filter-favourite overwrite confirmation.
import test from "node:test";
import assert from "node:assert/strict";
import { favOverwriteCount, favOverwritePrompt } from "../src/lib/favoverwrite.ts";

test("filter favourite overwrite asks about one item", () => {
  assert.equal(favOverwriteCount(), 1);
  assert.match(favOverwritePrompt("CDMX 大单"), /覆盖/);
});
