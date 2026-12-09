// A row that is showing but cannot run is not a missing row — and the menu
// helper must say so on the first look, not after three toggles.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { menuItemOutcome, disabledItemMessage, openMenuItem } from "../scripts/lib/menuitem.mjs";

function fakeApi({ probe, seen = ["导出列", "分卷导出…"] }) {
  const calls = { escape: 0, menu: 0, probe: 0, seen: 0 };
  return {
    calls,
    async sleep() {},
    async evaluate(code) {
      if (code.includes("Escape")) {
        calls.escape += 1;
        return true;
      }
      if (code.includes("menu > button")) {
        calls.menu += 1;
        return true;
      }
      if (code.includes("aria-disabled")) {
        calls.probe += 1;
        return probe;
      }
      calls.seen += 1;
      return seen;
    },
  };
}

test("existing and enabled: click once, with no listing needed", async () => {
  const api = fakeApi({ probe: { found: true, disabled: false, reason: "" } });
  await openMenuItem(api, "文件", "导出列");
  assert.equal(api.calls.probe, 1);
  assert.equal(api.calls.seen, 0);
  assert.equal(menuItemOutcome({ found: true, disabled: false }), "clicked");
});

test("disabled: one look is enough, and the error is about being unavailable", async () => {
  const api = fakeApi({ probe: { found: true, disabled: true, reason: "打包只支持整表全部列" } });
  await assert.rejects(() => openMenuItem(api, "文件", "分卷导出…"), (error) => {
    assert.match(error.message, /「分卷导出…」在「文件」菜单里，但当前不可用/);
    assert.match(error.message, /打包只支持整表全部列/);
    assert.doesNotMatch(error.message, /没有/);
    return true;
  });
  // No second pass: a disabled row will not become enabled by toggling the menu.
  assert.equal(api.calls.probe, 1);
  assert.equal(api.calls.escape, 1);
});

test("disabled without a reason still says it is not clickable now", () => {
  assert.equal(
    disabledItemMessage("文件", "导出列", ""),
    "「导出列」在「文件」菜单里，但当前不可用（按钮被禁用）",
  );
  assert.equal(menuItemOutcome({ found: true, disabled: true }), "disabled");
});

test("missing: retried three times, then reported as absent with what the menu held", async () => {
  const api = fakeApi({ probe: { found: false, disabled: false, reason: "" } });
  await assert.rejects(() => openMenuItem(api, "文件", "并不存在"), /文件菜单里没有并不存在（现有：导出列 \/ 分卷导出…）/);
  assert.equal(api.calls.probe, 3);
  assert.equal(menuItemOutcome({ found: false }), "retry");
});

test("the row's own rendering carries the disablement, and the reason is readable", () => {
  const bar = readFileSync(new URL("../src/components/MenuBar.tsx", import.meta.url), "utf8");
  assert.match(bar, /disabled=\{item\.disabled\}/);
  assert.match(bar, /aria-disabled=\{item\.disabled \|\| undefined\}/);
  // The reason has to be in the row's text, not only in a hover title.
  assert.match(bar, /\{item\.disabled && item\.disabledReason \? <em> — \{item\.disabledReason\}<\/em>/);
  const model = readFileSync(new URL("../src/lib/menus.ts", import.meta.url), "utf8");
  assert.match(model, /disabledReason\?: string;/);
});
