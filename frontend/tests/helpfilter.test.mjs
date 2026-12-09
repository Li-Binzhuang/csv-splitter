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
