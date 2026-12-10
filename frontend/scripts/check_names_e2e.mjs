// Headless acceptance for named ranges (area NM).
//
// Seeds two names, opens 视图 → 单元格名称…, and checks: one row per stored name,
// jumping to a name selects its first cell, deleting removes exactly one name,
// a name created from the current selection is stored, and A1-style names are
// refused with a readable reason.
//
// Prerequisites:
//   node frontend/scripts/check_names_e2e.mjs
//   CSVX_NAMES_FRONTEND=http://127.0.0.1:4173/
//   CSVX_NAMES_API=http://127.0.0.1:8765
//   CSVX_NAMES_CDP=http://127.0.0.1:9333
const FRONTEND = process.env.CSVX_NAMES_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_NAMES_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_NAMES_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("NAMES", "orders.csv");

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
    // The tab label can carry the edit marker, so compare the path it starts with.
    `(document.querySelector('.work-tab.active [role="tab"]')?.textContent.trim() ?? '').split(' · ')[0] === ${JSON.stringify(SHEET)}`,
    "sheet tab",
  );
  await sleep(600);
};

const openManager = async () => {
  await evaluate(`(() => {
    [...document.querySelectorAll('.menubar-row .menu > button')]
      .find((node) => node.textContent.trim() === '视图').click();
    return true;
  })()`);
  await sleep(200);
  const clicked = await evaluate(`(() => {
    const item = [...document.querySelectorAll('.menu-list .menu-item')]
      .find((node) => node.textContent.includes('单元格名称'));
    if (!item) return false;
    item.click();
    return true;
  })()`);
  if (!clicked) throw new Error("菜单里没有单元格名称");
  await waitFor("Boolean(document.querySelector('.name-manager-dialog'))", "name manager");
};

const managerRows = () => evaluate("document.querySelectorAll('[data-name-row]').length");
const storedNames = () =>
  evaluate(`(() => {
    const raw = localStorage.getItem('csvx.names.v1');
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
  { name: "标题行", startRow: 0, startCol: 0, endRow: 0, endCol: 5, at: "2026-12-01T00:00:00.000Z" },
  { name: "金额列", startRow: 1, startCol: 3, endRow: 40, endCol: 3, at: "2026-12-01T00:00:01.000Z" },
];
await evaluate(`(() => {
  for (const key of Object.keys(localStorage)) if (key.startsWith('csvx.')) localStorage.removeItem(key);
  localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)});
  localStorage.setItem('csvx.names.v1', JSON.stringify({ ${JSON.stringify(SHEET)}: ${JSON.stringify(seeded)} }));
  return true;
})()`);

await send("Page.navigate", { url: FRONTEND });
await sleep(1200);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual'))", "grid");
await openSheet();
await openManager();

const initialRows = await managerRows();
const initialStored = await storedNames();
const summary = await evaluate(`document.querySelector('.name-manager-dialog .hint').textContent.trim()`);
console.log(`manager: ${initialRows} row(s), stored: ${initialStored}, summary: ${summary}`);
check(
  "manager rows equal the stored name count",
  initialRows === initialStored && initialRows === 2,
  `rows=${initialRows} stored=${initialStored}`,
);
check("ranges read as A1-style labels", await evaluate(`(() => {
  const rows = [...document.querySelectorAll('[data-name-row]')];
  return rows.some((row) => row.children[1].textContent.trim() === 'A1:F1')
    && rows.some((row) => row.children[1].textContent.trim() === 'D2:D41');
})()`), "A1:F1 and D2:D41 present");

// Jump to the second name and read the notice.
await evaluate(`(() => {
  const row = [...document.querySelectorAll('[data-name-row]')].find((node) => node.dataset.nameRow === '金额列');
  row.querySelector('button').click();
  return true;
})()`);
await sleep(500);
const jumpNotice = await evaluate(`document.querySelector('.notice')?.textContent?.trim() ?? ''`);
check("jumping to a name reports it", /已跳转到「金额列」/.test(jumpNotice), jumpNotice);

// Delete the first name.
await evaluate(`(() => {
  const row = [...document.querySelectorAll('[data-name-row]')].find((node) => node.dataset.nameRow === '标题行');
  [...row.querySelectorAll('button')].at(-1).click();
  return true;
})()`);
await sleep(400);
const afterDelete = await managerRows();
const storedAfterDelete = await storedNames();
check(
  "deleting removes exactly one name",
  afterDelete === 1 && storedAfterDelete === 1,
  `rows=${afterDelete} stored=${storedAfterDelete}`,
);

// A1-style names must be refused in words.
await evaluate(`(() => {
  const input = document.querySelector('.name-manager-dialog input');
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  setter.call(input, 'A1');
  input.dispatchEvent(new Event('input', { bubbles: true }));
  return true;
})()`);
await sleep(150);
await evaluate(`(() => {
  [...document.querySelectorAll('.name-create button')].find((node) => node.textContent.includes('创建')).click();
  return true;
})()`);
await sleep(300);
const error = await evaluate(`document.querySelector('.name-manager-dialog .error')?.textContent?.trim() ?? ''`);
check(
  "a cell-address name is refused with a readable reason",
  /不能使用单元格地址/.test(error),
  error || "no error shown",
);

// Create a name from the current selection (click a grid cell first).
await evaluate(`document.querySelector('.name-manager-dialog .section-head .link-button').click()`);
await sleep(250);
await evaluate(`(() => {
  const cell = document.querySelector('.grid tbody tr td:nth-child(3)');
  cell.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
  cell.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }));
  cell.dispatchEvent(new MouseEvent('click', { bubbles: true }));
  return true;
})()`);
await sleep(400);
await openManager();
const selectionText = await evaluate(`document.querySelector('.name-create .name-range').textContent.trim()`);
console.log(`selection: ${selectionText}`);
await evaluate(`(() => {
  const input = document.querySelector('.name-manager-dialog input');
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  setter.call(input, '我的选区');
  input.dispatchEvent(new Event('input', { bubbles: true }));
  return true;
})()`);
await sleep(150);
await evaluate(`(() => {
  [...document.querySelectorAll('.name-create button')].find((node) => node.textContent.includes('创建')).click();
  return true;
})()`);
await sleep(400);
const rowsAfterCreate = await managerRows();
const storedAfterCreate = await storedNames();
check(
  "a name created from the selection is stored",
  rowsAfterCreate === 2 && storedAfterCreate === 2,
  `rows=${rowsAfterCreate} stored=${storedAfterCreate}`,
);
check(
  "the dialog shows the current selection as a range",
  /[A-Z]+[0-9]+/.test(selectionText) && !/未选中/.test(selectionText),
  selectionText,
);

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
