import test from "node:test";
import assert from "node:assert/strict";
import { busyReason, columnsReason } from "../src/lib/disabledreason.ts";

test("a disabled button says whether it is busy or has nothing to work on", () => {
  assert.equal(busyReason(false), undefined);
  assert.match(busyReason(true), /正在读取或写入/);
  assert.match(columnsReason(0, false), /没有可用的列/);
  assert.equal(columnsReason(3, false), undefined);
  assert.match(columnsReason(0, true), /正在读取/);
});
