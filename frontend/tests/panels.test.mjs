// Collapsible panels: toggle, restore only collapsed ids, tolerate garbage.
import test from "node:test";
import assert from "node:assert/strict";
import { COLLAPSIBLE_PANELS, isCollapsed, togglePanel } from "../src/lib/panels.ts";

test("toggle flips one panel and keeps the rest", () => {
  let state = {};
  state = togglePanel(state, "stats");
  assert.equal(state.stats, true);
  state = togglePanel(state, "stats");
  assert.equal(state.stats, false);
});

test("collapsed lookup is strict", () => {
  assert.equal(isCollapsed({ stats: true }, "stats"), true);
  assert.equal(isCollapsed({}, "stats"), false);
  assert.equal(isCollapsed({ stats: "yes" }, "stats"), false, "only booleans count");
});

test("the panel ids are a closed set", () => {
  assert.deepEqual([...COLLAPSIBLE_PANELS], [
    "stats",
    "validate",
    "book",
    "insights",
    "report",
    "catalog",
  ]);
});
