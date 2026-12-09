// A write notice belongs to the sheet that was written. Leaving it on screen after a tab switch let
// someone press 撤销 on an untouched sheet and take back an edit made in the other tab, while the
// sentence still said 已撤销上一步 — seen in a two-tab walkthrough.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const source = readFileSync(new URL("../src/components/DataTable.tsx", import.meta.url), "utf8");

test("switching sheets clears the notice and its undo offer", () => {
  const effect = source.match(/useEffect\(\(\) => \{[\s\S]{0,400}?\}, \[path\]\);/);
  assert.ok(effect, "a path-keyed effect must exist");
  const body = effect[0];
  for (const reset of ["setNoticeText(\"\")", "setNoticeUndo(null)", "setNoticeSeq("]) {
    assert.ok(body.includes(reset), `the effect must reset ${reset}`);
  }
});

test("the toolbar speaks the interface's language", () => {
  assert.match(source, /↶ 撤销/);
  assert.match(source, /↷ 重做/);
  assert.doesNotMatch(source, /↶ undo/);
  assert.doesNotMatch(source, /↷ redo/);
});

// The toolbar was the last English strip in a Chinese interface: 「⏮ first / rows 6–54 / painted 49 /
// journal 0 · cache 3 · scroll 12ms」. The numbers are useful, the words were not.
test("the table toolbar speaks Chinese and explains its counters", () => {
  for (const label of ["⏮ 首行", "末行 ⏭", "第 {range.from + 1}–{range.to} 行", "已绘制", "待撤销", "缓存", "渲染"]) {
    assert.ok(source.includes(label), `toolbar must render ${label}`);
  }
  for (const english of ["⏮ first", "last ⏭", "painted ", "journal {", "cache {cacheSize}", "scroll {renderMs}"]) {
    assert.ok(!source.includes(english), `toolbar must not render ${english}`);
  }
  assert.match(source, /title="改动日志条数 · 已缓存行数 · 上次渲染耗时"/);
});

// The tools drawer and its helpers were the last English island: 「冻结行 none」, 「1 row(s)」,
// 「🔒 locked」, 「bars on」, 「autofit off」 and search summaries reading 「3 hit row(s)」.
test("the drawer's helpers speak Chinese too", async () => {
  const { readFileSync } = await import("node:fs");
  const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
  const frozen = read("../src/lib/frozenrows.ts");
  assert.ok(frozen.includes("不冻结") && frozen.includes(" 行`"), "frozenLabel must be Chinese");
  const protection = read("../src/lib/protection.ts");
  assert.ok(protection.includes("已锁定") && protection.includes("可编辑"), "lockLabel must be Chinese");
  assert.ok(protection.includes("这张表已锁定"), "blockedNotice must be Chinese");
  const findall = read("../src/lib/findall.ts");
  assert.ok(findall.includes("行命中"), "search summaries must be Chinese");
  assert.ok(!/hit row\(s\)/.test(findall), "no hit row(s) left");
  const drawer = read("../src/components/DataTable.tsx");
  for (const english of ["bars on", "bars off", "autofit on", "autofit off", "row(s)"]) {
    assert.ok(!drawer.includes(english), `drawer must not render ${english}`);
  }
});
