// The empty folder used to be a dead end; every landing state now has one action.
import test from "node:test";
import assert from "node:assert/strict";
import { landingPlan } from "../src/lib/firstscreen.ts";

const base = { loadError: "", fileCount: 3, landing: false, hasRecent: false };

test("an unreadable directory still offers a way out", () => {
  const plan = landingPlan({ ...base, loadError: "serve 没响应" });
  assert.equal(plan.action, "choose-folder");
  assert.match(plan.label, /目录/);
  assert.match(plan.text, /无法读取目录/);
});

test("an empty folder offers a sample before asking where you keep files", () => {
  const plan = landingPlan({ ...base, fileCount: 0 });
  // A first run has nothing to open; the button asks the server for the demo sheet and opens it, so the product shows a
  // table without the reader finding a CSV first.
  assert.equal(plan.action, "create-sample");
  assert.match(plan.label, /示例/);
  assert.match(plan.text, /还没有表格/);
});

test("all tabs closed: reopen, recent first when there is one", () => {
  const recent = landingPlan({ ...base, landing: true, hasRecent: true });
  assert.equal(recent.action, "recent");
  assert.match(recent.label, /最近/);
  const first = landingPlan({ ...base, landing: true, hasRecent: false });
  assert.equal(first.action, "open-first");
});

test("the normal case needs no button at all", () => {
  const plan = landingPlan(base);
  assert.equal(plan.action, "none");
  assert.equal(plan.label, "");
});

// A first-run button that does nothing is worse than no button: 统计某一列 asked `commands.current["panel:stats"]`, but the drawer
// belongs to the shell, so the click was a silent no-op. The step now dispatches through the shell like the menu does.
test("every first-run step lands somewhere the shell can reach", async () => {
  const { FIRST_RUN_STEPS } = await import("../src/lib/firstrun.ts");
  const { MENUS } = await import("../src/lib/menus.ts");
  const menuIds = new Set(MENUS.flatMap((menu) => menu.items.map((item) => item.id)));
  for (const step of FIRST_RUN_STEPS) {
    // 这几步由外壳（App）直接处理，不经过菜单表：抽屉、示例导出、目录体检。
    const shellHandled =
      step.id.startsWith("panel:") || step.id === "export-sample" || step.id === "folder-health";
    assert.ok(
      shellHandled || menuIds.has(step.id),
      `${step.label}（${step.id}）既不是 shell 处理的，也不在任何菜单里`,
    );
  }
});

// The strip celebrates the sample sheet; the thing a new reader usually wants next is their own data, and finding that meant hunting
// through the 文件 menu on their own. Say the way there.
test("the first-run strip also says how to bring your own table", async () => {
  const { readFileSync } = await import("node:fs");
  const source = readFileSync(new URL("../src/components/DataTable.tsx", import.meta.url), "utf8");
  assert.match(source, /换成你自己的表格/);
  assert.match(source, /文件 → 打开表格/);
});

// The sample is an entrance, not a cage: someone whose data lives in another folder must be able to switch without first looking at
// the example and hunting for the gear. And the panel is opened *for* that field, so the caret belongs in it.
test("the empty state offers both the sample and another folder", async () => {
  const { readFileSync } = await import("node:fs");
  const app = readFileSync(new URL("../src/App.tsx", import.meta.url), "utf8");
  assert.match(app, /换成我的文件夹/);
  assert.match(app, /plan\.action ===\s*"create-sample"/);
  const menu = readFileSync(new URL("../src/components/SettingsMenu.tsx", import.meta.url), "utf8");
  assert.match(menu, /folderRef\.current\?\.focus\(\)/, "打开面板时应把光标送到目录框");
  assert.match(menu, /aria-label="服务目录"/);
});

// 「第二天」的两条路：标签会被恢复（0 次点击），关掉标签后落点条给「重新打开最近的文件」（1 次点击）。两者都不需要记路径。
test("the day-after path is zero or one click, never a path to remember", () => {
  const withRecent = landingPlan({ ...base, landing: true, hasRecent: true });
  assert.equal(withRecent.action, "recent");
  assert.match(withRecent.label, /最近/);
  const withoutRecent = landingPlan({ ...base, landing: true, hasRecent: false });
  assert.equal(withoutRecent.action, "open-first");
});
