// Headless acceptance for the conditional-format rule manager (area CM).
//
// Seeds three rules for one sheet, opens 格式 → 条件格式管理器… and checks that
// the manager shows exactly one row per stored rule, that deleting a row removes
// exactly one rule from storage, that the count survives a reload, and that
// 全部清除 empties the sheet's list.
//
// Prerequisites:
//   node frontend/scripts/check_rules_e2e.mjs
//   CSVX_RULES_FRONTEND=http://127.0.0.1:4173/   (serve frontend/dist)
//   CSVX_RULES_API=http://127.0.0.1:8765         (a running csvx serve)
//   CSVX_RULES_CDP=http://127.0.0.1:9333         (chrome --headless --remote-debugging-port)
const FRONTEND = process.env.CSVX_RULES_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_RULES_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_RULES_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("RULES", "orders.csv");

import { fixtureSheet } from "./lib/fixture.mjs";

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function connect() {
  for (let attempt = 0; attempt < 40; attempt += 1) {
    try {
      const list = await (await fetch(`${CDP}/json/list`)).json();
      const page = list.find((item) => item.type === "page");
      if (page) {
        const socket = new WebSocket(page.webSocketDebuggerUrl);
        await new Promise((resolve, reject) => {
          socket.onopen = resolve;
          socket.onerror = reject;
        });
        return socket;
      }
    } catch {
      // chrome still starting
    }
    await sleep(250);
  }
  throw new Error(`no Chrome page target on ${CDP}`);
}

const ws = await connect();
let id = 0;
const pending = new Map();
ws.onmessage = (event) => {
  const message = JSON.parse(event.data);
  if (message.id && pending.has(message.id)) {
    const { resolve, reject } = pending.get(message.id);
    pending.delete(message.id);
    if (message.error) reject(new Error(JSON.stringify(message.error)));
    else resolve(message.result);
  }
};
function send(method, params = {}) {
  id += 1;
  const mine = id;
  ws.send(JSON.stringify({ id: mine, method, params }));
  return new Promise((resolve, reject) => pending.set(mine, { resolve, reject }));
}
async function evaluate(expression) {
  const result = await send("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
  });
  if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
  return result.result.value;
}
async function waitFor(expression, label, timeoutMs = 30000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (await evaluate(expression)) return true;
    await sleep(150);
  }
  throw new Error(`timeout waiting for ${label}`);
}

const assertions = [];
const check = (name, ok, detail) => {
  assertions.push({ name, ok });
  console.log(`${ok ? "PASS" : "FAIL"} ${name}${detail ? ` — ${detail}` : ""}`);
};

const openSheet = async () => {
  await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
  await sleep(250);
  await evaluate(`(() => {
    const row = [...document.querySelectorAll('.settings-panel .settings-row')]
      .find((node) => node.textContent.includes('打开表格'));
    const select = row.querySelector('select');
    const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
    setter.call(select, ${JSON.stringify(SHEET)});
    select.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  })()`);
  await sleep(800);
  await evaluate(`(() => {
    if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click();
    return true;
  })()`);
  await waitFor(
    `document.querySelector('.work-tab.active [role="tab"]')?.textContent.trim() === ${JSON.stringify(SHEET)}`,
    "sheet tab",
  );
  await sleep(600);
};

const openManager = async () => {
  await evaluate(`(() => {
    [...document.querySelectorAll('.menubar-row .menu > button')]
      .find((node) => node.textContent.trim() === '格式').click();
    return true;
  })()`);
  await sleep(200);
  const clicked = await evaluate(`(() => {
    const item = [...document.querySelectorAll('.menu-list .menu-item')]
      .find((node) => node.textContent.includes('条件格式管理器'));
    if (!item) return false;
    item.click();
    return true;
  })()`);
  if (!clicked) throw new Error("菜单里没有条件格式管理器");
  await waitFor("Boolean(document.querySelector('.rule-manager-dialog'))", "rule manager dialog");
};

const managerRows = () => evaluate("document.querySelectorAll('[data-rule-row]').length");
const storedRules = () =>
  evaluate(`(() => {
    const raw = localStorage.getItem('csvx.rules.v1');
    if (!raw) return 0;
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed[${JSON.stringify(SHEET)}]) ? parsed[${JSON.stringify(SHEET)}].length : 0;
  })()`);

await send("Page.enable");
await send("Runtime.enable");
await send("Emulation.setDeviceMetricsOverride", {
  width: 1440,
  height: 900,
  deviceScaleFactor: 1,
  mobile: false,
});
await send("Page.navigate", { url: FRONTEND });
await sleep(1500);

const seeded = [
  { id: "e2e-1", column: "amount", op: ">=", value: "1000", color: "#ffd6d6" },
  { id: "e2e-2", column: "city", op: "~", value: "Pue", color: "#ffe6bf" },
  { id: "e2e-3", column: "note", op: "empty", value: "", color: "#d8f2d8" },
];
await evaluate(`(() => {
  for (const key of Object.keys(localStorage)) if (key.startsWith('csvx.')) localStorage.removeItem(key);
  localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)});
  localStorage.setItem('csvx.rules.v1', JSON.stringify({ ${JSON.stringify(SHEET)}: ${JSON.stringify(seeded)} }));
  return true;
})()`);

await send("Page.navigate", { url: FRONTEND });
await sleep(1200);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual'))", "grid");
await openSheet();

await openManager();
const initialRows = await managerRows();
const initialStored = await storedRules();
const summary = await evaluate(
  `document.querySelector('.rule-manager-dialog .hint').textContent.trim()`,
);
console.log(`manager: ${initialRows} row(s), stored: ${initialStored}, summary: ${summary}`);

check("manager rows equal the stored rule count", initialRows === initialStored && initialRows === 3, `rows=${initialRows} stored=${initialStored}`);
check("the summary counts rules and columns in words", /3 条规则 · 覆盖 3 列/.test(summary), summary);
check(
  "each row names its column and colour",
  await evaluate(`(() => {
    const rows = [...document.querySelectorAll('[data-rule-row]')];
    return rows.length > 0 && rows.every((row) => row.children[1].textContent.trim() !== '' && row.querySelector('.rule-swatch'));
  })()`),
  "column + swatch on every row",
);

// Delete the middle rule: one row and one stored rule disappear.
await evaluate(`(() => {
  const rows = [...document.querySelectorAll('[data-rule-row]')];
  rows[1].querySelector('button').click();
  return true;
})()`);
await sleep(400);
const afterDelete = await managerRows();
const storedAfterDelete = await storedRules();
check(
  "deleting a row removes exactly one stored rule",
  afterDelete === 2 && storedAfterDelete === 2,
  `rows=${afterDelete} stored=${storedAfterDelete}`,
);

// Close, reload, reopen: the remaining rules are still there.
await evaluate(`document.querySelector('.rule-manager-dialog .section-head .link-button').click()`);
await sleep(250);
await send("Page.navigate", { url: FRONTEND });
await sleep(1200);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual'))", "grid after reload");
await openSheet();
await openManager();
const afterReload = await managerRows();
check("the rule list survives a reload", afterReload === 2, `rows=${afterReload}`);

// 全部清除 empties the sheet's list and drops the storage key.
await evaluate(`(() => {
  [...document.querySelectorAll('.rule-manager-dialog .dialog-actions button')]
    .find((node) => node.textContent.trim() === '全部清除').click();
  return true;
})()`);
await sleep(400);
const afterClear = await managerRows();
const storedAfterClear = await storedRules();
const emptyHint = await evaluate(
  `[...document.querySelectorAll('.rule-manager-dialog p.hint')].at(-1)?.textContent ?? ''`,
);
check(
  "clearing all leaves no rows and no stored list",
  afterClear === 0 && storedAfterClear === 0,
  `rows=${afterClear} stored=${storedAfterClear}`,
);
check("the empty manager explains where rules come from", /还没有规则/.test(emptyHint), emptyHint.slice(0, 40));

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
