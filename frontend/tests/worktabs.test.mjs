// Open-workbook tabs: one tab per opened file, closing hands over to a
// neighbour, the strip survives a reload and drops dead files.
import test from "node:test";
import assert from "node:assert/strict";
import {
  WORK_TABS_MAX,
  closeTab,
  openTab,
  parseTabs,
  pruneTabs,
  stepTab,
  tabAriaLabel,
  tabCount,
  tabLabel,
  tabPositionLabel,
  tabSlots,
  activateTab,
} from "../src/lib/worktabs.ts";

const tab = (path, dir = ".") => ({ path, dir });

// Acceptance for area AR: the strip renders exactly one tab per open file.
test("tab count equals the number of open files", () => {
  const opened = ["orders.csv", "sub/big.csv", "notes.tsv", "rates.csv", "extra.csv"];
  let tabs = [];
  opened.forEach((path, index) => {
    tabs = openTab(tabs, tab(path));
    assert.equal(tabCount(tabs), index + 1, `after opening ${path}`);
    assert.equal(tabSlots(tabs, path).length, index + 1, "one slot per file");
  });
  assert.equal(tabCount(tabs), opened.length);
  assert.deepEqual(
    tabSlots(tabs, "rates.csv").filter((slot) => slot.active).map((slot) => slot.path),
    ["rates.csv"],
  );
});

test("re-opening an open file keeps one tab and refreshes its folder", () => {
  let tabs = openTab([], tab("orders.csv", "."));
  tabs = openTab(tabs, tab("orders.csv", "sub"));
  assert.equal(tabCount(tabs), 1);
  assert.equal(tabs[0].dir, "sub");
});

test("closing the active tab hands over to the right, then the left", () => {
  let tabs = ["a.csv", "b.csv", "c.csv"].reduce((list, path) => openTab(list, tab(path)), []);

  let result = closeTab(tabs, "b.csv", "b.csv");
  assert.deepEqual(result.tabs.map((entry) => entry.path), ["a.csv", "c.csv"]);
  assert.equal(result.active, "c.csv", "the right neighbour takes over");

  result = closeTab(result.tabs, "c.csv", "c.csv");
  assert.equal(result.active, "a.csv", "with nothing on the right, go left");

  result = closeTab(result.tabs, "a.csv", "a.csv");
  assert.deepEqual(result.tabs, []);
  assert.equal(result.active, "", "an empty strip shows the landing view");
});

test("closing a background tab leaves the grid where it is", () => {
  const tabs = ["a.csv", "b.csv", "c.csv"].reduce((list, path) => openTab(list, tab(path)), []);
  const result = closeTab(tabs, "a.csv", "c.csv");
  assert.equal(result.active, "c.csv");
  assert.deepEqual(result.tabs.map((entry) => entry.path), ["b.csv", "c.csv"]);
  assert.deepEqual(closeTab(tabs, "missing.csv", "c.csv"), { tabs, active: "c.csv" });
});

test("the strip caps at WORK_TABS_MAX and drops the oldest tab", () => {
  let tabs = [];
  for (let index = 0; index < WORK_TABS_MAX + 2; index += 1) {
    tabs = openTab(tabs, tab(`f${index}.csv`));
  }
  assert.equal(tabCount(tabs), WORK_TABS_MAX);
  assert.equal(tabs[0].path, "f2.csv");
  assert.equal(tabs.at(-1).path, `f${WORK_TABS_MAX + 1}.csv`);
});

test("labels are basenames, and same-named files keep their folder", () => {
  assert.equal(tabLabel("big.csv"), "big.csv");
  assert.equal(tabLabel("sub/big.csv"), "big.csv");
  assert.equal(tabLabel("sub/deep/orders.csv"), "orders.csv");
  const tabs = [tab("a/big.csv"), tab("b/big.csv"), tab("solo.csv")];
  assert.deepEqual(
    tabSlots(tabs, "a/big.csv").map((slot) => slot.label),
    ["a/big.csv", "b/big.csv", "solo.csv"],
  );
});

test("positions read 2 / 3 and the aria label names the slot", () => {
  const tabs = ["a.csv", "b.csv", "c.csv"].reduce((list, path) => openTab(list, tab(path)), []);
  assert.equal(tabPositionLabel(tabs, "b.csv"), "2 / 3");
  assert.equal(tabPositionLabel(tabs, "nope.csv"), "0 / 3");
  const slot = tabSlots(tabs, "b.csv")[1];
  assert.equal(tabAriaLabel(slot), "b.csv，第 2 个，共 3 个");
});

test("arrow keys wrap along the strip and ignore an unknown active file", () => {
  const tabs = ["a.csv", "b.csv", "c.csv"].reduce((list, path) => openTab(list, tab(path)), []);
  assert.equal(stepTab(tabs, "c.csv", 1), "a.csv", "wraps forward");
  assert.equal(stepTab(tabs, "a.csv", -1), "c.csv", "wraps backward");
  assert.equal(stepTab(tabs, "b.csv", 1), "c.csv");
  assert.equal(stepTab(tabs, "gone.csv", 1), "a.csv");
  assert.equal(stepTab([], "a.csv", 1), "");
  assert.equal(stepTab(tabs, "b.csv", 1).length > 0, true);
});

test("activating a tab only accepts a path that is open", () => {
  const tabs = [tab("a.csv"), tab("b.csv")];
  assert.equal(activateTab(tabs, "b.csv", "a.csv"), "b.csv");
  assert.equal(activateTab(tabs, "zzz.csv", "a.csv"), "a.csv");
});

test("restoring drops tabs whose file disappeared, and keeps other folders", () => {
  const stored = JSON.stringify([
    { path: "orders.csv", dir: "." },
    { path: "gone.csv", dir: "." },
    { path: "sub/keep.csv", dir: "sub" },
  ]);
  const tabs = parseTabs(stored);
  assert.deepEqual(tabs.map((entry) => entry.path), ["orders.csv", "gone.csv", "sub/keep.csv"]);
  const pruned = pruneTabs(tabs, ["orders.csv"], ".");
  assert.deepEqual(pruned.map((entry) => entry.path), ["orders.csv", "sub/keep.csv"]);
});

test("parsing rejects garbage and de-duplicates stored tabs", () => {
  assert.deepEqual(parseTabs(null), []);
  assert.deepEqual(parseTabs("not json"), []);
  assert.deepEqual(parseTabs("[1,2]"), []);
  assert.deepEqual(parseTabs(JSON.stringify([{ path: "", dir: "." }, { path: "a.csv" }])), []);
  assert.deepEqual(
    parseTabs(JSON.stringify([{ path: "a.csv", dir: "." }, { path: "a.csv", dir: "x" }])),
    [{ path: "a.csv", dir: "." }],
  );
  const many = Array.from({ length: WORK_TABS_MAX + 3 }, (_, index) => ({
    path: `f${index}.csv`,
    dir: ".",
  }));
  assert.equal(parseTabs(JSON.stringify(many)).length, WORK_TABS_MAX);
});
