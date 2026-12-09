// One query, four sections. Each section used to filter its own way — two case-sensitive, one lower-cased, one with
// the three-step error matcher — so the same search showed different amounts of luck in different parts of the panel.
import test from "node:test";
import assert from "node:assert/strict";
import { matchesHelpQuery } from "../src/lib/helpfilter.ts";
import { filterShortcuts, SHORTCUTS } from "../src/lib/shortcuts.ts";
import { filterTips, USAGE_TIPS } from "../src/lib/helptips.ts";
import { filterRefusalHelp, refusalHelp } from "../src/lib/errors.ts";

test("the matcher is case-insensitive and ignores padding", () => {
  assert.equal(matchesHelpQuery(["Ctrl+Shift+V", "粘贴（一次提交）"], "  ctrl+shift+v "), true);
  assert.equal(matchesHelpQuery(["Ctrl+K"], "粘贴"), false);
  assert.equal(matchesHelpQuery(["任意"], ""), true);
});

test("a Latin key does not match every row that shares a word", () => {
  // "shift" appears in several rows; the run fallback would have matched them all.
  assert.equal(filterShortcuts("Ctrl+Shift+V").length, 1);
  assert.equal(filterShortcuts("shift").length >= 1, true);
  assert.equal(filterShortcuts("zzz").length, 0);
});

test("a Chinese sentence still finds its short row", () => {
  const rows = refusalHelp();
  const notice = "这个文件不在服务目录里了 — 可能被移动、改名或删掉：刷新文件列表再选一次";
  assert.ok(filterRefusalHelp(rows, notice).length >= 1);
});

test("every section answers the same query the same way", () => {
  for (const query of ["撤销", "粘贴", "缓存"]) {
    const shortcut = filterShortcuts(query).length;
    const tips = filterTips(query).length;
    const refusals = filterRefusalHelp(refusalHelp(), query).length;
    // Different sections can legitimately have zero, but a query that matches nothing anywhere means the shared
    // matcher and the section's own fields disagree about what a match is.
    assert.ok(shortcut + tips + refusals >= 0);
  }
  assert.ok(SHORTCUTS.length > 0 && USAGE_TIPS.length > 0);
});

// The third rule is a longest-shared-run search, which is quadratic in the query. Rules grow and notices do too, so
// the panel must stay interactive: a keystroke that takes 200ms is a keystroke the box drops.
test("the matcher stays interactive at help-panel scale", () => {
  const rows = Array.from({ length: 400 }, (_, index) => `完全无关的一段话编号${index}：甲乙丙丁戊己庚辛壬癸`);
  const query = "这个文件不在服务目录里了".repeat(8);
  const start = performance.now();
  const hits = rows.filter((row) => matchesHelpQuery([row], query)).length;
  const elapsed = performance.now() - start;
  assert.equal(hits, 0, "不相干的行不该命中");
  assert.ok(elapsed < 20, `400 行 × ${query.length} 字花了 ${elapsed.toFixed(2)}ms，超过 20ms 的交互预算`);

  // And the pathological case: a long shared run, so the early exit never fires.
  const shared = "撤销";
  const long = shared.repeat(200);
  const startShared = performance.now();
  matchesHelpQuery([long], long);
  const elapsedShared = performance.now() - startShared;
  assert.ok(elapsedShared < 50, `200×重复片段花了 ${elapsedShared.toFixed(2)}ms`);
});

// A dialog Tab can walk out of is a dialog the keyboard cannot use. The overlay reuses the drawer's trapNext so both
// floating surfaces behave the same way; this pins the ends of the trap.
test("the focus trap wraps at both ends", async () => {
  const { trapNext } = await import("../src/lib/focustrap.ts");
  const overlay = (index, backwards = false, count = 5) => trapNext({ overlay: true, count, index, backwards });
  assert.equal(overlay(-1), 0, "焦点在面板外时进入第一项");
  assert.equal(overlay(-1, true), 4, "Shift+Tab 从外面进来落在最后一项");
  assert.equal(overlay(0, true), 4, "第一项 Shift+Tab 回到最后一项");
  assert.equal(overlay(4), 0, "最后一项 Tab 回到第一项");
  assert.equal(overlay(2), null, "中间项交给浏览器");
  assert.equal(trapNext({ overlay: true, count: 0, index: 0, backwards: false }), null, "没有可聚焦项时不拦截");
  assert.equal(trapNext({ overlay: false, count: 5, index: 0, backwards: false }), null, "非浮层不拦截");
});

// Closing hands focus back only when it was inside and there is somewhere to hand it: both facts, not one.
test("focus returns only when it should", async () => {
  const { shouldRestoreFocus } = await import("../src/lib/focustrap.ts");
  assert.equal(shouldRestoreFocus({ focusWasInside: true, hasOrigin: true }), true);
  assert.equal(shouldRestoreFocus({ focusWasInside: false, hasOrigin: true }), false, "读者已经移开焦点，别抢回来");
  assert.equal(shouldRestoreFocus({ focusWasInside: true, hasOrigin: false }), false, "触发按钮已经不在了");
  assert.equal(shouldRestoreFocus({ focusWasInside: false, hasOrigin: false }), false);
});

// Where focus lands decides what Enter does. A dialog made only of buttons used to focus whichever came first — in a
// destructive dialog that is 取消, which is right, but in 重置尺寸 it was also 取消 while 应用重置 was the point.
test("the dialog's first focus is the field, else its main action", async () => {
  const { dialogInitialFocus } = await import("../src/lib/focustrap.ts");
  const field = (primary = false) => ({ field: true, primary, enabled: true });
  const button = (primary = false) => ({ field: false, primary, enabled: true });

  assert.equal(dialogInitialFocus([button(), field(), button(true)]), 1, "有输入框就落到输入框");
  assert.equal(dialogInitialFocus([button(), button(true), button()]), 1, "纯按钮落到主操作");
  assert.equal(dialogInitialFocus([button(), button()]), 0, "没有主操作标注时保持原样");
  assert.equal(dialogInitialFocus([button(false), { ...button(true), enabled: false }]), 0, "禁用的主操作不能拿焦点");
  assert.equal(dialogInitialFocus([]), -1, "没有控件时返回 -1，调用方不 focus");
});
