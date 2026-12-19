// 焦点探针：节流、变化判定、句子。
import test from "node:test";
import assert from "node:assert/strict";
import {
  PROBE_THROTTLE_MS,
  changedElsewhere,
  changedElsewhereSentence,
  shouldProbe,
  sourceChangedSentence,
  bothChangedSentence,
} from "../src/lib/focusprobe.ts";

test("the first focus always probes, then the throttle holds", () => {
  assert.equal(shouldProbe(1000, 0), true);
  assert.equal(shouldProbe(2500, 1000), false, "5 秒内不重复探");
  assert.equal(shouldProbe(6000, 1000), true, "超过 5 秒才探下一次");
});

test("three quick switches produce one probe, not three", () => {
  let last = 0;
  let probes = 0;
  for (const offset of [0, 1410, 2820]) {
    const now = 10_000 + offset;
    if (shouldProbe(now, last)) {
      probes += 1;
      last = now;
    }
  }
  assert.equal(probes, 1, "连切三次只探一次");
});

test("only a different stamp counts as changed", () => {
  assert.equal(changedElsewhere("6:102:1797402280", "6:103:1797402299"), true);
  assert.equal(changedElsewhere("6:102:1797402280", "6:102:1797402280"), false);
  assert.equal(changedElsewhere("", "6:102"), false, "没有基准时不猜");
});

test("the sentence says the screen is stale and offers one action", () => {
  const line = changedElsewhereSentence();
  assert.match(line, /被别处改过/);
  assert.match(line, /刷新看最新值/);
  assert.ok(!/自动刷新/.test(line), "不自动刷新");
});

test("the throttle constant carries the measured reasoning", () => {
  assert.equal(PROBE_THROTTLE_MS, 5000);
});

test("the source sentence names the external writer, not a browser edit", () => {
  const line = sourceChangedSentence();
  assert.match(line, /底稿/);
  assert.match(line, /Excel|同步工具/);
  assert.match(line, /刷新看最新值/);
  assert.ok(!/自动刷新/.test(line), "不自动刷新");
});

test("both causes are named, not collapsed into one", () => {
  const line = bothChangedSentence();
  assert.match(line, /底稿/);
  assert.match(line, /编辑记录/);
  assert.match(line, /未保存/);
});
