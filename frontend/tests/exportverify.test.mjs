import { test } from "node:test";
import assert from "node:assert/strict";
import { verifyResultLine } from "../src/lib/exportverify.ts";

test("a passing verification keeps the backend's byte-identical sentence", () => {
  const line = verifyResultLine(["merged 4 chunk(s), 1,001 records", "校验通过：拼回的 CSV 与源文件逐字节相同（1001 行）"]);
  assert.match(line, /校验通过/);
  assert.match(line, /逐字节相同/);
  assert.match(line, /1001 行/);
});

test("a failing verification keeps the byte offset and both sizes", () => {
  const line = verifyResultLine(["校验失败：第 17 字节起不同（源 900 字节，拼回 901 字节）"]);
  assert.match(line, /校验失败/);
  assert.match(line, /第 17 字节/);
});

test("no verification message means no second line", () => {
  assert.equal(verifyResultLine(["merged 2 chunk(s), 10 records"]), null);
  assert.equal(verifyResultLine(undefined), null);
});
