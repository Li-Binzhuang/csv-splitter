// Empty imported file explanation.
import test from "node:test";
import assert from "node:assert/strict";
import { emptyFileHint, isEmptyImport } from "../src/lib/favemptyfile.ts";

test("empty import file gets one explanation", () => {
  assert.match(emptyFileHint(), /没有可用收藏/);
  assert.equal(emptyFileHint().length > 0, true);
  assert.equal(isEmptyImport(0), true);
  assert.equal(isEmptyImport(1), false);
});
