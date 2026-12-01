// Duplicate name derivation.
import test from "node:test";
import assert from "node:assert/strict";
import { copyCount, copyName } from "../src/lib/favcopy.ts";

test("copy name avoids collisions", () => {
  assert.equal(copyName("A", []), "A 副本");
  assert.equal(copyName("A", ["A", "A 副本"]), "A 副本 2");
  assert.equal(copyName("A", ["A 副本", "A 副本 2"]), "A 副本 3");
  assert.equal(copyCount(), 1);
});
