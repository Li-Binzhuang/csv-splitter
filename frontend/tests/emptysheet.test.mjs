// 0 rows means four different things; say which one.
import test from "node:test";
import assert from "node:assert/strict";
import { emptySheetState } from "../src/lib/emptysheet.ts";

test("a file that will not open says so, and does not blame the filter", () => {
  const state = emptySheetState({
    total: 0,
    columnCount: 0,
    hasFilter: false,
    sheetError: "has no header row",
  });
  assert.equal(state.kind, "no-header");
  assert.match(state.title, /读不出表头/);
  assert.match(state.hint, /导入追加/);
});

test("a header-only table is finished, not broken", () => {
  const state = emptySheetState({ total: 0, columnCount: 3, hasFilter: false });
  assert.equal(state.kind, "no-rows");
  assert.match(state.title, /只有表头/);
});

test("an empty filter is the user's own doing", () => {
  const state = emptySheetState({ total: 0, columnCount: 3, hasFilter: true });
  assert.equal(state.kind, "filtered");
  assert.match(state.hint, /放宽或清除筛选/);
});

test("only the filter that matched nothing gets a one-click undo", () => {
  // The file is fine and the condition is not, so undoing the condition is the whole fix.
  const filtered = emptySheetState({ total: 0, columnCount: 3, hasFilter: true });
  assert.equal(filtered.clearable, true);
  // The other three are states of the file: there is no condition to clear, and a button
  // that "clears the filter" would do nothing visible and read as broken.
  for (const state of [
    emptySheetState({ total: 0, columnCount: 3, hasFilter: false }),
    emptySheetState({ total: 0, columnCount: 0, hasFilter: false }),
    emptySheetState({ total: 0, columnCount: 0, hasFilter: false, sheetError: "no header row" }),
    emptySheetState({ total: 5, columnCount: 3, hasFilter: true }),
  ]) {
    assert.equal(state.clearable, false, state.kind);
  }
});

test("no columns and no error still means the header did not parse", () => {
  assert.equal(emptySheetState({ total: 0, columnCount: 0, hasFilter: false }).kind, "no-header");
});

test("rows present means nothing to explain", () => {
  const state = emptySheetState({ total: 1, columnCount: 2, hasFilter: false });
  assert.equal(state.kind, "none");
  assert.equal(state.title, "");
});

test("every empty state can hand the user the right help", async () => {
  const { filterShortcuts } = await import("../src/lib/shortcuts.ts");
  const { filterTips } = await import("../src/lib/helptips.ts");
  const states = [
    emptySheetState({ total: 0, columnCount: 3, hasFilter: true }),
    emptySheetState({ total: 0, columnCount: 3, hasFilter: false }),
    emptySheetState({ total: 0, columnCount: 0, hasFilter: false }),
    emptySheetState({ total: 0, columnCount: 0, hasFilter: false, sheetError: "no header row" }),
  ];
  for (const state of states) {
    // The query must land on at least one row of the help, or the button opens nothing.
    const hits = filterShortcuts(state.helpQuery).length + filterTips(state.helpQuery).length;
    assert.ok(hits > 0, `${state.kind}/${state.title}: 帮助里搜不到「${state.helpQuery}」`);
  }
  assert.equal(emptySheetState({ total: 5, columnCount: 3, hasFilter: false }).helpQuery, "");
});
