// Chart themes: lookup, fallback and stable palette sizes.
import test from "node:test";
import assert from "node:assert/strict";
import { CHART_THEMES, themeById, themeColors, themeLabel } from "../src/lib/charttheme.ts";

test("themes resolve and unknown falls back to default", () => {
  assert.equal(themeById("sunset").label, "落日橙");
  assert.equal(themeById("missing").id, "default");
  assert.equal(themeColors("forest")[0], "#2b8a3e");
  assert.equal(themeLabel("mono"), "单色灰");
  assert.equal(CHART_THEMES.every((theme) => theme.colors.length >= 6), true);
});
