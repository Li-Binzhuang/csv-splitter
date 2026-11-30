// Filter logic: parameter selection and labels for AND/OR.
import test from "node:test";
import assert from "node:assert/strict";
import { modeHint, modeLabel, modeParam, nextMode } from "../src/lib/filterlogic.ts";

test("the mode chooses where or whereAny, and empty means neither", () => {
  assert.deepEqual(modeParam("city=Puebla|amount>=500", "all"), { where: "city=Puebla|amount>=500" });
  assert.deepEqual(modeParam("city=Puebla|amount>=500", "any"), { whereAny: "city=Puebla|amount>=500" });
  assert.deepEqual(modeParam("   ", "any"), {});
});

test("labels and toggling read like the dialog", () => {
  assert.equal(modeLabel("all"), "全部满足");
  assert.equal(modeLabel("any"), "任一满足");
  assert.equal(nextMode("all"), "any");
  assert.equal(nextMode("any"), "all");
});

test("a single clause is honestly described as identical", () => {
  assert.equal(modeHint("city=Puebla", "any"), "单条件：全部满足与任一满足相同");
  assert.equal(modeHint("city=Puebla|amount>=500", "any"), "2 个条件 · 任一满足");
  assert.equal(modeHint("", "all"), "单条件：全部满足与任一满足相同");
});
