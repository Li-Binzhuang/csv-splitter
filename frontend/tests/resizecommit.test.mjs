// Resize commit: one notice per finished drag.
import test from "node:test";
import assert from "node:assert/strict";
import { commitCount, commitHint } from "../src/lib/resizecommit.ts";

test("resize commit echoes the saved width", () => {
  assert.equal(commitHint({ column: "city", width: 120.4 }), "city 宽度已保存 · 120px");
  assert.equal(commitCount([{ column: "a", width: 80 }, { column: "b", width: 90 }]), 2);
});
