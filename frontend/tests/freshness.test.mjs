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
