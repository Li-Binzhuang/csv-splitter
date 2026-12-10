#!/usr/bin/env node
// The five steps from docs/WORKFLOW_AUDIT.md, measured again by the gate instead of by hand.
//
// Each step is timed against a budget; a step that takes more than twice its recorded number fails with
// the measurement printed, because "the fifth step got slower" is the only way a product feels broken
// without any test going red.
//
// Prerequisites are started by scripts/check_workflow_gate.sh: a serve rooted at a directory holding
// `orders.csv`, a static host over frontend/dist, and headless Chrome with the CDP port open.
//
//   CSVX_WF_API=http://127.0.0.1:9100 CSVX_WF_WEB=http://127.0.0.1:4175 \
//   CSVX_WF_CDP=http://127.0.0.1:9340 node frontend/scripts/check_workflow_e2e.mjs [--json]
import { fixtureSheet } from "./lib/fixture.mjs";
import { readFileSync } from "node:fs";
import { connect } from "./lib/cdp.mjs";
import { openSheet } from "./lib/opensheet.mjs";

const API = process.env.CSVX_WF_API ?? "http://127.0.0.1:9100";
const WEB = process.env.CSVX_WF_WEB ?? "http://127.0.0.1:4175/";
const CDP = process.env.CSVX_WF_CDP ?? "http://127.0.0.1:9340";
const SHEET = fixtureSheet("WF", "orders.csv");
const LIMIT = Number(process.env.CSVX_WF_LIMIT ?? 0);
const BASELINE_PATH = process.env.CSVX_WF_BASELINE ?? "";
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// Budgets come from the recorded medians, doubled: a step that doubles is the only slowdown a user
// would call broken, and anything tighter turns a laptop's thermal state into a red gate.
const baseline = (() => {
  if (!BASELINE_PATH) return { steps: {} };
  try {
    return JSON.parse(readFileSync(BASELINE_PATH, "utf8"));
  } catch {
    return { steps: {} };
  }
})();
const budgets = Object.fromEntries(
  Object.entries(baseline.steps ?? {}).map(([name, ms]) => [name, Math.round(ms * 2)]),
);

const cdp = await connect(CDP);
const { send, evaluate } = cdp;
const steps = [];
const record = (name, ms, ok, detail) => {
  steps.push({ name, ms, ok, detail });
  console.log(`${ok ? "PASS" : "FAIL"} ${name} — ${ms}ms — ${detail}`);
};

const budget = (name) => (LIMIT > 0 ? LIMIT : (budgets[name] ?? Number.MAX_SAFE_INTEGER));

try {
  // 1. open the sheet
  let started = Date.now();
  const rows = await openSheet(API, { url: WEB, sheet: SHEET, cdp: { send, evaluate, delay } });
  const loadMs = Date.now() - started;
  const total = await evaluate(
    `[...document.querySelectorAll('*')].filter((n) => n.children.length === 0 && /共 .* 行/.test(n.textContent)).map((n) => n.textContent.trim())[0] ?? ''`,
  );
  record("1 打开+导入", loadMs, loadMs <= budget("open") && rows > 0, `${rows} 行在屏幕上，状态行「${total}」`);

  // 2. filter by the first value the dialog offers
  started = Date.now();
  await evaluate(`(() => {
    const button = [...document.querySelectorAll('.menubar-row .menu > button')].find((b) => b.textContent.trim() === '数据');
    button?.click();
    return Boolean(button);
  })()`);
  await delay(300);
  await evaluate(`(() => {
    const item = [...document.querySelectorAll('.menu-list .menu-item')].find((b) => b.textContent.includes('筛选'));
    item?.click();
    return Boolean(item);
  })()`);
  await delay(700);
  // Pick the low-cardinality column: the dialog offers the first column's values by default, and
  // filtering on an id gives one row — a workflow demo that then has nothing to edit.
  await evaluate(`(() => {
    const select = [...document.querySelectorAll('.dialog select')][0];
    const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
    setter.call(select, 'city'); select.dispatchEvent(new Event('change', { bubbles: true }));
    return select.value;
  })()`);
  await delay(600);
  const filtered = await evaluate(`(() => {
    const row = [...document.querySelectorAll('.dialog label, .dialog li, .dialog div')]
      .find((n) => n.textContent.trim().startsWith('paris') && n.querySelector('input[type=checkbox]'));
    const box = row?.querySelector('input[type=checkbox]');
    box?.click();
    const apply = [...document.querySelectorAll('.dialog button')].find((b) => b.textContent.trim().startsWith('按选中值筛选'));
    apply?.click();
    return apply ? true : false;
  })()`);
  let count = "";
  for (let attempt = 0; attempt < 60; attempt += 1) {
    count = await evaluate(
      `[...document.querySelectorAll('*')].filter((n) => n.children.length === 0 && /共 .* 行/.test(n.textContent)).map((n) => n.textContent.trim())[0] ?? ''`,
    );
    if (count && !count.includes(total.replace(/[^\d,]/g, ""))) break;
    await delay(100);
  }
  const filterMs = Date.now() - started;
  record("2 筛选", filterMs, filtered && filterMs <= budget("filter") && count !== total, `${total} → ${count}`);

  // 3. edit a cell, confirm, and check the notice offers undo
  started = Date.now();
  // The grid may render a row-number cell before the columns, and a filtered view may drop it — so the
  // header index is offset by the difference between the two cells counts rather than assumed equal.
  const amountAt = await evaluate(`(() => {
    const heads = [...document.querySelectorAll('.grid thead th')].map((h) => h.textContent.trim());
    const head = heads.findIndex((h) => h.includes('amount'));
    const row = [...document.querySelectorAll('.grid tbody tr')].find((r) => r.children.length >= 2);
    if (head < 0 || !row) return -1;
    const offset = row.children.length - heads.length;
    return head + Math.max(0, offset);
  })()`);
  // Wait for real cell text: the grid paints skeleton cells ("…") before the values arrive, and a
  // double-click on a placeholder opens nothing — that cost one flaky red run.
  for (let attempt = 0; attempt < 60; attempt += 1) {
    const text = await evaluate(`(() => {
      const row = [...document.querySelectorAll('.grid tbody tr')].find((r) => r.children.length >= 2);
      return row?.children[${amountAt}]?.textContent?.trim() ?? '';
    })()`);
    if (text && text !== "…") break;
    await delay(100);
  }
  const edited = await evaluate(`(() => {
    const row = [...document.querySelectorAll('.grid tbody tr')].find((r) => r.children.length >= 5);
    if (!row) return null;
    const cell = row.children[${amountAt}];
    if (!cell) return null;
    cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    return true;
  })()`);
  let input = null;
  for (let attempt = 0; attempt < 30; attempt += 1) {
    input = await evaluate(`Boolean(document.querySelector('.editing input'))`);
    if (input) break;
    await delay(100);
  }
  if (input) {
    await evaluate(`(() => {
      const field = document.querySelector('.editing input');
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
      setter.call(field, '777.77');
      field.dispatchEvent(new Event('input', { bubbles: true }));
      field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
      return field.value;
    })()`);
  }
  let confirmed = false;
  for (let attempt = 0; attempt < 30; attempt += 1) {
    confirmed = await evaluate(`(() => {
      const button = [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === '确认写入');
      if (!button) return false;
      button.click();
      return true;
    })()`);
    if (confirmed) break;
    await delay(100);
  }
  let notice = "";
  let undo = false;
  for (let attempt = 0; attempt < 50; attempt += 1) {
    notice = await evaluate(`document.querySelector('.notice')?.textContent?.trim() ?? ''`);
    if (/写入/.test(notice)) break;
    await delay(100);
  }
  undo = await evaluate(`Boolean([...document.querySelectorAll('.notice-action')].find((b) => /撤销/.test(b.textContent)))`);
  const editMs = Date.now() - started;
  const shape = await evaluate(`(() => {
    const row = [...document.querySelectorAll('.grid tbody tr')].find((r) => r.children.length >= 2);
    return row ? { cells: row.children.length, texts: [...row.children].map((c) => c.textContent.trim().slice(0, 8)) } : null;
  })()`);
  record(
    "3 编辑单元格",
    editMs,
    Boolean(edited && confirmed) && undo && editMs <= budget("edit"),
    `amount 列=${amountAt} 行=${JSON.stringify(shape)} 提示「${notice.slice(0, 30)}」撤销=${undo}`,
  );

  // 4. export the filtered result: the request must carry the filter and come back fast
  started = Date.now();
  await evaluate(`performance.clearResourceTimings(); 'ok'`);
  await evaluate(`(() => {
    const button = [...document.querySelectorAll('.menubar-row .menu > button')].find((b) => b.textContent.trim() === '文件');
    button?.click();
    return Boolean(button);
  })()`);
  await delay(300);
  await evaluate(`(() => {
    const item = [...document.querySelectorAll('.menu-list .menu-item')].find((b) => b.textContent.trim() === '导出 CSV');
    item?.click();
    return Boolean(item);
  })()`);
  await delay(2500);
  const request = await evaluate(
    `performance.getEntriesByType('resource').filter((e) => /\\/export/.test(e.name)).map((e) => e.name)[0] ?? ''`,
  );
  const exportMs = Date.now() - started;
  record("4 导出筛选结果", exportMs, /where=/.test(request) && exportMs <= budget("export"), request.slice(0, 80));

  // 5. reload: the edit and the undo chain must still be there
  started = Date.now();
  const again = await openSheet(API, { url: WEB, sheet: SHEET, cdp: { send, evaluate, delay } });
  const kept = await evaluate(`(() => {
    const rows = [...document.querySelectorAll('.grid tbody tr')].filter((r) => r.children.length >= 5);
    return rows.some((r) => [...r.children].some((c) => c.textContent.trim() === '777.77'));
  })()`);
  const undoAfter = await evaluate(`Boolean([...document.querySelectorAll('button')].find((b) => /撤销/.test(b.textContent) && !b.disabled))`);
  const reloadMs = Date.now() - started;
  record("5 重开页面", reloadMs, Boolean(again) && kept && undoAfter && reloadMs <= budget("reload"), `编辑仍在=${kept}，撤销可用=${undoAfter}`);

  const failed = steps.filter((step) => !step.ok);
  const totalMs = steps.reduce((sum, step) => sum + step.ms, 0);
  console.log(`workflow_steps=${steps.length} failed=${failed.length} total_ms=${totalMs}`);
  // Machine-readable row for the history file: the stage compares budgets, the series answers
  // "has this been creeping up for a week?".
  const keyed = { open: steps[0].ms, filter: steps[1].ms, edit: steps[2].ms, export: steps[3].ms, reload: steps[4].ms };
  console.log(`workflow_json=${JSON.stringify({ steps: keyed, total_ms: totalMs })}`);
  if (process.argv.includes("--json")) console.log(JSON.stringify(steps));
  process.exitCode = failed.length === 0 ? 0 : 1;
} finally {
  cdp.close();
}
