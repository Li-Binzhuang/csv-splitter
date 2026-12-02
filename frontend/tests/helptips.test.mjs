// The help must name buttons that exist: a tip pointing at a label nobody renders is a lie.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { USAGE_TIPS, filterTips } from "../src/lib/helptips.ts";

test("every tip names a label that the interface actually renders", () => {
  for (const tip of USAGE_TIPS) {
    const body = readFileSync(new URL(`../src/${tip.source}`, import.meta.url), "utf8");
    // Menu labels carry an ellipsis; the tip names the words, not the punctuation.
    assert.ok(body.includes(tip.label), `${tip.label} is not in ${tip.source}`);
  }
});

test("every tip explains where the thing is, in a full sentence", () => {
  for (const tip of USAGE_TIPS) {
    assert.ok(tip.where.length > 12, tip.label);
    assert.ok(/[。—]/.test(tip.where), `${tip.label} needs a sentence, not a fragment`);
  }
});

test("searching finds a tip by its button or by its words", () => {
  assert.deepEqual(filterTips("恢复").map((tip) => tip.label), ["恢复这次筛选"]);
  assert.ok(filterTips("状态栏").some((tip) => tip.label === "恢复这次筛选"));
  assert.ok(filterTips("状态栏").some((tip) => tip.label === "分隔符"));
  assert.equal(filterTips("").length, USAGE_TIPS.length);
  assert.deepEqual(filterTips("没有这个东西"), []);
});
