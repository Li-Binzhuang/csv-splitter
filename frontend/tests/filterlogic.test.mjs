// Filter logic: parameter selection and labels for AND/OR.
import test from "node:test";
import assert from "node:assert/strict";
import { isFilterMode, loadFilterModes, modeFor, modeHint, modeLabel, modeParam, nextMode, saveFilterMode } from "../src/lib/filterlogic.ts";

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

test("a saved mode comes back per file, anything else reads as all", () => {
  assert.equal(isFilterMode("any"), true);
  assert.equal(isFilterMode("or"), false);
  assert.equal(modeFor({ "big.csv": "any" }, "big.csv"), "any");
  assert.equal(modeFor({ "big.csv": "any" }, "orders.csv"), "all");
  assert.equal(modeFor({}, "big.csv"), "all");
});

test("save then load round-trips through localStorage", () => {
  const data = new Map();
  globalThis.localStorage = {
    getItem: (key) => data.get(key) ?? null,
    setItem: (key, value) => data.set(key, value),
  };
  saveFilterMode("big.csv", "any");
  saveFilterMode("orders.csv", "all");
  assert.deepEqual(loadFilterModes(), { "big.csv": "any", "orders.csv": "all" });
  delete globalThis.localStorage;
});
