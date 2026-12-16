// One guard per dangerous click, declared in one place.
import test from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { GUARD_PATHS, duplicateGuards } from "../src/lib/guards.ts";

test("every guard path points at a module that exists and exports its decision function", () => {
  for (const guard of GUARD_PATHS) {
    const body = readFileSync(new URL(`../src/${guard.module}`, import.meta.url), "utf8");
    assert.ok(
      body.includes(`export function ${guard.decides}`) || body.includes(`${guard.decides}(`),
      `${guard.id}: ${guard.decides} 未在 ${guard.module} 找到`,
    );
  }
});

test("no action is guarded twice", () => {
  assert.deepEqual(duplicateGuards(GUARD_PATHS.map((guard) => guard.id)), []);
});

test("closing a tab is guarded in exactly one place", () => {
  const close = GUARD_PATHS.filter((guard) => guard.id === "close-tab");
  assert.equal(close.length, 1);
  assert.equal(close[0].module, "lib/closeguard.ts");
});

test("the old two-click close guard is gone, not merely bypassed", () => {
  const body = readFileSync(new URL("../src/App.tsx", import.meta.url), "utf8");
  assert.ok(!body.includes("discardArmed"), "App 里不应再有第二套关闭守卫");
  assert.ok(!body.includes("closeGuardMessage"), "旧的提示条也应一并删除");
});

test("duplicateGuards reports the repeated id once", () => {
  assert.deepEqual(duplicateGuards(["a", "b", "a", "a"]), ["a"]);
});

test("each guard can explain itself in the help", () => {
  for (const guard of GUARD_PATHS) {
    assert.ok(guard.label.length > 1, guard.id);
    assert.ok(guard.cost.length > 8, `${guard.id} needs to say what a careless click costs`);
  }
});

test("the help renders that list from the same table, not a copy", () => {
  const body = readFileSync(new URL("../src/components/HelpOverlay.tsx", import.meta.url), "utf8");
  assert.ok(body.includes("GUARD_PATHS"), "帮助必须从 guards.ts 读取，不能另写一份");
  assert.ok(body.includes("会先问你一句的动作"), "缺少这一节标题");
  // A hardcoded label would mean two lists to keep in step.
  for (const guard of GUARD_PATHS) {
    assert.ok(!body.includes(`>${guard.label}<`), `${guard.label} 被硬写进了组件`);
  }
});

test("the help keeps its title fixed while the body scrolls", () => {
  const body = readFileSync(new URL("../src/components/HelpOverlay.tsx", import.meta.url), "utf8");
  const sheet = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
  assert.ok(body.includes('className="help-body"'), "帮助正文需要独立的滚动容器");
  // The header must sit outside that container, or it scrolls away with the content.
  const headerAt = body.indexOf('className="section-head"');
  const bodyAt = body.indexOf('className="help-body"');
  assert.ok(headerAt > 0 && bodyAt > headerAt, "标题应在滚动区之外");
  // The search decides what is listed; scrolling must not hide it.
  const searchAt = body.indexOf('className="hint help-search"');
  assert.ok(searchAt > headerAt && searchAt < bodyAt, "搜索框应固定在标题之下、滚动区之上");
  assert.match(sheet, /\.help-body\s*{[^}]*overflow:\s*auto/s);
  assert.match(sheet, /\.help-sheet\s*{[^}]*max-height/s);
});

test("no dialog may grow past the window — small screens included", () => {
  const sheet = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
  assert.match(sheet, /\.dialog\s*{[^}]*max-height:\s*\d+vh/s, "对话框需要限高，否则小屏会把按钮顶出窗外");
  assert.match(sheet, /\.dialog\s*{[^}]*overflow:\s*auto/s, "超出的内容要在框内滚动");
  // The narrow-screen floor: a fixed 340px min-width would overflow a 320px phone.
  assert.match(sheet, /\.dialog\s*{[^}]*min-width:\s*min\(/s);
  // Without border-box the padding lands outside the cap and the top goes off screen.
  assert.match(sheet, /\.dialog\s*{[^}]*box-sizing:\s*border-box/s);
  assert.match(sheet, /\.help-sheet\s*{[^}]*box-sizing:\s*border-box/s);
});

test("every test file on disk is wired into some npm script", () => {
  // Two files passed when run by hand and never ran in the suite (reportkinds, reportpaths,
  // R1566/R1567). The same check then found 21 older files in exactly that state — every one
  // still meaningful, one already broken (filterop had lost an import and rotted quietly).
  // They are all wired now, so the allowlist is gone: a new file must be wired the day it
  // lands, not after it has stopped passing.
  const pkg = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
  const wired = Object.values(pkg.scripts).join(" ");
  const dir = new URL("./", import.meta.url).pathname;
  const files = readdirSync(dir).filter((name) => name.endsWith(".test.mjs"));
  const unwired = files.filter((name) => !wired.includes(`tests/${name}`));
  assert.deepEqual(unwired, [], "新测试文件必须挂到某个 npm 脚本");
});

test("no lib module is kept alive only by its own test", () => {
  // chartlegend and rowjump both had a passing test and no caller: the components had moved
  // to chartgroups and goto years of refactors ago. A test that only exercises dead code is
  // worse than no test — it reports health for something nobody runs.
  const libDir = new URL("../src/lib/", import.meta.url).pathname;
  const srcDir = new URL("../src/", import.meta.url).pathname;
  const modules = readdirSync(libDir)
    .filter((name) => name.endsWith(".ts") && !name.endsWith(".d.ts"))
    .map((name) => name.slice(0, -3));
  const sources = [];
  const walk = (dir) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      if (entry.isDirectory()) walk(join(dir, entry.name));
      else if (/\.tsx?$/.test(entry.name)) sources.push(join(dir, entry.name));
    }
  };
  walk(srcDir);
  const dead = modules.filter((mod) => {
    const pattern = new RegExp(`from\\s+"[^"]*(^|/)${mod}(\\.ts)?["]`);
    return !sources.some((file) => {
      const body = readFileSync(file, "utf8");
      // A module importing itself does not count.
      return !file.endsWith(`/lib/${mod}.ts`) && pattern.test(body);
    });
  });
  assert.deepEqual(dead.sort(), [], "这些 lib 模块没有任何调用方，只在测试里活着");
});

test("the grid's layers stay in the order that makes scrolling readable", () => {
  // Measured contract (R1574): header cells 4, row-number gutter 3/4, frozen header 3,
  // frozen body cells and frozen rows 2. A body cell must never paint over the header, and
  // the corner must sit above both, or a scrolled table loses the row/column it belongs to.
  const css = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
  const block = (selector) => {
    const at = css.indexOf(`${selector} {`);
    assert.ok(at > 0, `缺少规则 ${selector}`);
    const body = css.slice(at, css.indexOf("}", at));
    const match = body.match(/z-index:\s*(\d+)/);
    return match ? Number(match[1]) : null;
  };
  const frozenCell = block(".grid th.frozen,\n.grid td.frozen");
  const frozenHeader = block(".grid thead th.frozen");
  const gutters = css.match(/\.grid th\.row-number,\n\.grid td\.row-number \{[^}]*z-index:\s*(\d+)/);
  const corner = css.match(/\.grid thead th\.row-number \{[^}]*z-index:\s*(\d+)/);
  assert.ok(frozenCell !== null && frozenHeader !== null && gutters && corner);
  assert.ok(frozenHeader > frozenCell, "冻结表头要盖住冻结正文");
  assert.ok(Number(gutters[1]) > frozenCell, "行号槽要盖住正文单元格");
  assert.ok(Number(corner[1]) > Number(gutters[1]), "表头角落要压在最上面");
});

test("the frozen block ends with a line, so its neighbour does not look adjacent", () => {
  const css = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
  assert.match(
    css,
    /\.grid tbody\.frozen-body > \.frozen-row:last-child td\s*\{[^}]*border-bottom:\s*2px/s,
    "冻结行与滚动窗口之间要有更重的分隔线",
  );
});

// 「刷新」按钮必须真的重读。这一类今晚中招三次（两处「再看一遍」只刷元数据 + 体检勾选不收敛），
// 所以把规则写成守卫：**onClick 里出现 refreshMeta 就失败**，只允许「出错重试」那一处
// （出错时块缓存本来就是空的，重试走 refreshMeta 没有半刷问题）。
test("a refresh button renders rows, so it must not call refreshMeta", () => {
  const body = readFileSync(new URL("../src/components/DataTable.tsx", import.meta.url), "utf8");
  const inlineRefresh = [...body.matchAll(/onClick={[^}]*refreshMeta\([^}]*}/g)];
  assert.equal(
    inlineRefresh.length,
    1,
    `发现 ${inlineRefresh.length} 处 onClick 里直接调 refreshMeta；刷新按钮应走 reloadSheet（清块缓存 + 重读首屏）`,
  );
  // 唯一允许的一处必须紧挨着「出错重试」，不能变成新的常态。
  const retry = /state === "error"[\s\S]{0,600}refreshMeta\(/i.test(body);
  assert.ok(retry, "唯一允许的 refreshMeta 按钮应仍是出错时的「重试」");
});

test("the reload path clears the block cache before re-reading", () => {
  const body = readFileSync(new URL("../src/components/DataTable.tsx", import.meta.url), "utf8");
  const reload = body.slice(body.indexOf("const reloadSheet"), body.indexOf("const reloadSheet") + 500);
  assert.ok(reload.includes("cacheRef.current.clear()"), "reloadSheet 必须先清块缓存，否则格子仍来自旧数据");
  assert.ok(reload.includes("refreshMeta()"), "reloadSheet 还要重读元数据");
});
