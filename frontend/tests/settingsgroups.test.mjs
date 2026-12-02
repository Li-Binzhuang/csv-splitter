// Settings are grouped, and the grouping must cover every row exactly once.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { SETTINGS_GROUPS, settingsRowOrder } from "../src/lib/settingsgroups.ts";

test("three groups, each with a plain-language note", () => {
  assert.deepEqual(SETTINGS_GROUPS.map((group) => group.id), ["connection", "files", "appearance"]);
  for (const group of SETTINGS_GROUPS) {
    assert.ok(group.label.length > 0, group.id);
    assert.ok(group.note.length > 8, `${group.id} needs a real sentence`);
  }
});

test("every settings row appears in exactly one group", () => {
  const rows = settingsRowOrder();
  assert.deepEqual(rows, [...new Set(rows)], "a row may not appear twice");
  assert.deepEqual(rows, ["服务状态", "服务地址", "服务目录", "打开表格", "对比文件", "主题"]);
});

test("the panel renders from the group model, not from a copied list", () => {
  const body = readFileSync(new URL("../src/components/SettingsMenu.tsx", import.meta.url), "utf8");
  // The headings live in the model; the component must read it rather than repeat it.
  assert.ok(body.includes("SETTINGS_GROUPS"), "panel must render the shared group model");
  assert.ok(body.includes("settings-group"), "groups must be marked in the DOM");
  assert.ok(body.includes("{group.label}"), "the heading comes from the model");
  for (const group of SETTINGS_GROUPS) {
    assert.ok(!body.includes(`>${group.label}<`), `${group.label} is duplicated in the component`);
  }
});
