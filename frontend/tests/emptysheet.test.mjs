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

test("no columns and no error still means the header did not parse", () => {
  assert.equal(emptySheetState({ total: 0, columnCount: 0, hasFilter: false }).kind, "no-header");
});

test("rows present means nothing to explain", () => {
  const state = emptySheetState({ total: 1, columnCount: 2, hasFilter: false });
  assert.equal(state.kind, "none");
  assert.equal(state.title, "");
});
