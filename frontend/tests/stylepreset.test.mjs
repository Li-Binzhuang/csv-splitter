// Table style presets: a preset declares N classes, the grid carries exactly N,
// and switching or clearing never leaves a stale class behind.
import test from "node:test";
import assert from "node:assert/strict";
import {
  PRESET_CLASSES,
  STYLE_PRESETS,
  appliedClasses,
  gridClassName,
  parsePresetStore,
  presetById,
  presetFor,
  presetLabel,
  presetSummary,
  withPreset,
} from "../src/lib/stylepreset.ts";

// Acceptance for area EV: applied classes === the preset's declared classes.
test("every preset applies exactly the classes it declares", () => {
  assert.equal(STYLE_PRESETS.length, 5);
  for (const preset of STYLE_PRESETS) {
    const applied = appliedClasses(preset.id);
    assert.equal(applied.length, preset.classes.length, preset.id);
    assert.deepEqual(applied, preset.classes);
    const className = gridClassName(preset.id).split(" ");
    assert.equal(className[0], "grid", "the base class survives");
    assert.equal(className.filter((name) => name.startsWith("p-")).length, preset.classes.length);
  }
  assert.deepEqual(appliedClasses("report"), ["p-header", "p-stripes", "p-grid"]);
  assert.deepEqual(appliedClasses("default"), []);
});

test("unknown ids fall back to the default preset", () => {
  assert.equal(presetById("nope").id, "default");
  assert.deepEqual(appliedClasses("nope"), []);
  assert.equal(presetLabel("stripes"), "斑马纹");
});

test("switching presets never keeps the previous classes", () => {
  const report = gridClassName("report");
  const stripes = gridClassName("stripes");
  assert.equal(report.includes("p-header"), true);
  assert.equal(stripes.includes("p-header"), false, "header class dropped");
  assert.equal(stripes.includes("p-grid"), false, "grid class dropped");
  // A stale class on the base string is stripped, not duplicated.
  const cleaned = gridClassName("default", "grid p-stripes p-header");
  assert.equal(cleaned, "grid");
});

test("the summary names the preset and its class count", () => {
  assert.equal(presetSummary("report"), "报告风 · 3 个样式");
  assert.equal(presetSummary("default"), "默认 · 无额外样式");
});

test("the store is per sheet and drops the default entry", () => {
  let store = withPreset({}, "orders.csv", "stripes");
  store = withPreset(store, "big.csv", "report");
  assert.equal(presetFor(store, "orders.csv"), "stripes");
  assert.equal(presetFor(store, "big.csv"), "report");
  store = withPreset(store, "big.csv", "default");
  assert.deepEqual(Object.keys(store), ["orders.csv"], "default leaves no key");
  assert.equal(presetFor(store, "big.csv"), "default", "missing sheet reads as default");
});

test("stored presets parse defensively", () => {
  assert.deepEqual(parsePresetStore(null), {});
  assert.deepEqual(parsePresetStore("not json"), {});
  assert.deepEqual(parsePresetStore("[]"), {});
  assert.deepEqual(
    parsePresetStore(JSON.stringify({ "a.csv": "report", "b.csv": "nope", "c.csv": 5 })),
    { "a.csv": "report" },
  );
  assert.deepEqual(PRESET_CLASSES.length, 4);
});
