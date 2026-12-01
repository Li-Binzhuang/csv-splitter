// Height commit: one notice per finished height drag.
import test from "node:test";
import assert from "node:assert/strict";
import { heightCommitCount, heightCommitHint } from "../src/lib/heightcommit.ts";

test("height commit echoes the saved height", () => {
  assert.equal(heightCommitHint(40.6), "行高已保存 · 41px");
  assert.equal(heightCommitCount([28, 40]), 2);
});
