// 只显示、不轮询：一分钟内不说，超过就说清楚「几分钟前」并给出下一步。
import test from "node:test";
import assert from "node:assert/strict";
import { freshness, FRESHNESS_THRESHOLD_MS } from "../src/lib/freshness.ts";

test("a fresh sheet says nothing", () => {
  assert.equal(freshness(0), null);
  assert.equal(freshness(FRESHNESS_THRESHOLD_MS - 1), null);
});

test("a minute-old sheet says how old and what to do", () => {
  const line = freshness(3 * 60_000);
  assert.ok(line);
  assert.match(line.sentence, /3 分钟前/);
  assert.match(line.sentence, /点旁边的「再看一遍」/);
  assert.ok(!line.sentence.includes("**"), line.sentence);
});

test("an hour-old sheet switches to hours without losing the advice", () => {
  const line = freshness(90 * 60_000);
  assert.match(line.sentence, /1 小时 30 分前/);
  assert.match(line.sentence, /再看一遍/);
});

// 12-17：同一个年龄，状态栏和面板不许有两种说法（90 分钟曾一个说「1 小时 30 分前」、
// 一个说「1 小时前」）。两条路径都从 `relativeAge` 取同一句，所以这里直接对撞。
test("the status bar and the footprint panel phrase the same age the same way", async () => {
  const { footprintReadAt } = await import("../src/lib/footprint.ts");
  const readAt = new Date(2026, 11, 16, 14, 32, 0).getTime();
  for (const minutes of [1, 3, 59, 61, 90, 121, 300, 874, 1440, 1500]) {
    const now = readAt + minutes * 60_000;
    const statusBar = freshness(minutes * 60_000);
    const age = statusBar && statusBar.sentence.match(/(\d+ 分钟|\d+ 小时(?: \d+ 分)?|\d+ 天)前/);
    const panel = footprintReadAt(readAt, now).match(/（(.+?)）/);
    assert.ok(age && panel, `${minutes} 分钟：有一边没说年龄`);
    assert.equal(age[1] + "前", panel[1], `${minutes} 分钟：两边说法不一致`);
  }
});
