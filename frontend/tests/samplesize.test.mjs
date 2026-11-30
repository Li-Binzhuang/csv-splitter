// Sampling size: readable text, copy text and label.
import test from "node:test";
import assert from "node:assert/strict";
import { samplingCopyText, samplingLabel, samplingText } from "../src/lib/samplesize.ts";

test("text distinguishes exact scans from samples", () => {
  assert.equal(samplingText(5000000, 50000, false), "5,000,000 行 · 采样 50,000 行 · 采样视图");
  assert.equal(samplingText(5000000, 5000000, true), "5,000,000 行 · 精确扫描全部行");
});

test("copy text is machine-friendly and the label names the mode", () => {
  assert.equal(samplingCopyText(20120, 20120, true), "20120\t20120\texact");
  assert.equal(samplingCopyText(20120, 5000, false), "20120\t5000\tsampled");
  assert.equal(samplingLabel(true), "复制规模（精确）");
  assert.equal(samplingLabel(false), "复制规模（采样）");
});
