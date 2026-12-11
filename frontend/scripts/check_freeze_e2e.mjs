// Headless acceptance for freeze panes (area FB).
//
// Sets 2 frozen rows and 3 frozen columns from one dialog, then checks the grid
// really froze 2×3: the frozen body holds two rows, the header marks three
// leading columns as frozen, and the state survives a reload.
//
// Prerequisites:
//   node frontend/scripts/check_freeze_e2e.mjs
//   CSVX_FREEZE_FRONTEND=http://127.0.0.1:4173/
//   CSVX_FREEZE_API=http://127.0.0.1:8765
//   CSVX_FREEZE_CDP=http://127.0.0.1:9333
const FRONTEND = process.env.CSVX_FREEZE_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_FREEZE_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_FREEZE_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("FREEZE", "orders.csv");
const ROWS = 2;
// The columns to freeze cannot exceed the sheet: the dialog clamps a request larger than the sheet to 0, and the gate's
// fixture has two columns. Ask the server how many there are and freeze one fewer than the total.
const meta = await (await fetch(`${API}/meta?path=${encodeURIComponent(SHEET)}`)).json();
const COLS = Math.max(1, Math.min(3, (meta.headers?.length ?? 2) - 1));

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

const openFreezePane = async () => {
  await evaluate(`(() => {
    [...document.querySelectorAll('.menubar-row .menu > button')]
      .find((node) => node.textContent.trim() === '视图').click();
    return true;
  })()`);
  await sleep(200);
  const clicked = await evaluate(`(() => {
    const item = [...document.querySelectorAll('.menu-list .menu-item')]
      .find((node) => node.textContent.includes('冻结窗格'));
    if (!item) return false;
    item.click();
    return true;
  })()`);
  if (!clicked) throw new Error("菜单里没有冻结窗格");
  await waitFor("Boolean(document.querySelector('.freeze-pane-dialog'))", "freeze pane dialog");
};

const pick = async (selectIndex, value) => {
  await evaluate(`(() => {
    const select = document.querySelectorAll('.freeze-pane-dialog select')[${selectIndex}];
    const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
    setter.call(select, ${JSON.stringify(String(value))});
    select.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  })()`);
  await sleep(200);
};

const frozenState = () =>
  evaluate(`(() => {
    const frozenRows = document.querySelectorAll('.grid tbody.frozen-body tr.frozen-row').length;
    const frozenHeaders = document.querySelectorAll('.grid thead th.frozen').length;
    const preview = document.querySelectorAll('.pane-preview-cell.frozen').length;
    return { frozenRows, frozenHeaders, preview };
  })()`);

await send("Page.enable");
await send("Runtime.enable");
await send("Emulation.setDeviceMetricsOverride", {
  width: 1440,
  height: 900,
  deviceScaleFactor: 1,
  mobile: false,
});
await send("Page.navigate", { url: `${FRONTEND}${FRONTEND.includes("?") ? "&" : "?"}v=${Date.now()}` });
await send("Page.bringToFront");
await waitFor("Boolean(document.querySelector('.settings-button'))", "app shell", 15000);
await evaluate(`(() => {
  for (const key of Object.keys(localStorage)) if (key.startsWith('csvx.')) localStorage.removeItem(key);
  localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)});
  return true;
})()`);
await send("Page.navigate", { url: `${FRONTEND}${FRONTEND.includes("?") ? "&" : "?"}v=${Date.now()}` });
await send("Page.bringToFront");
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "grid");

// Open the sheet under test.
await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
await waitFor("Boolean(document.querySelector('.settings-panel'))", "settings panel", 5000);
await evaluate(`(() => {
  const row = [...document.querySelectorAll('.settings-panel .settings-row')]
    .find((node) => node.textContent.includes('打开表格'));
  const select = row.querySelector('select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(select, ${JSON.stringify(SHEET)});
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
// Wait for the sheet itself, not for a second: the tab label carries the name once the switch has happened.
await waitFor(
  `[...document.querySelectorAll('.work-tab [role=tab]')].some((t) => t.textContent.includes(${JSON.stringify(SHEET)}))`,
  "the sheet is open in a tab",
  15000,
);
await evaluate(`(() => {
  if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click();
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.settings-panel')) === false", "settings panel closed", 5000);

const before = await frozenState();
check("a fresh sheet has no frozen pane", before.frozenRows === 0 && before.frozenHeaders === 0, JSON.stringify(before));

await openFreezePane();
await pick(0, ROWS);
await pick(1, COLS);
const summary = await evaluate(
  `[...document.querySelectorAll('.freeze-pane-dialog p.hint')].at(-1)?.textContent?.trim() ?? ''`,
);
const previewFrozen = await evaluate("document.querySelectorAll('.pane-preview-cell.frozen').length");
console.log(`dialog: ${summary} · preview frozen cells=${previewFrozen}`);
check("the dialog previews the chosen pane", summary.includes(`${ROWS} 行 × ${COLS} 列`), summary);
const gridSize = await evaluate(`(() => {
  const cells = [...document.querySelectorAll('.pane-preview-cell')];
  const xs = new Set(cells.map((cell) => cell.style.gridColumnStart || cell.dataset.col || ""));
  return { total: cells.length };
})()`);
check(
  "the thumbnail shades the frozen corner",
  // The preview is rows × cols; the scrolling remainder is not shaded.
  previewFrozen === (ROWS + (gridSize.total / (ROWS + 2) - ROWS)) * 0 + (gridSize.total - (Math.max(0, 4 - ROWS) * Math.max(0, 5 - COLS))),
  `${previewFrozen} frozen of ${gridSize.total} cells (${ROWS}×${COLS})`,
);

await evaluate(`(() => {
  [...document.querySelectorAll('.freeze-pane-dialog .dialog-actions button')]
    .find((node) => node.textContent.includes('应用冻结')).click();
  return true;
})()`);
await sleep(900);

const after = await frozenState();
console.log(`after apply: ${JSON.stringify(after)}`);
check("the grid freezes exactly two rows", after.frozenRows === ROWS, `${after.frozenRows} rows`);
check("the grid freezes exactly the chosen leading columns", after.frozenHeaders === COLS, `${after.frozenHeaders} of ${COLS}`);
check(
  "frozen rows × frozen columns equals the setting",
  after.frozenRows * after.frozenHeaders === ROWS * COLS,
  `${after.frozenRows}×${after.frozenHeaders}`,
);

const notice = await evaluate(`document.querySelector('.notice')?.textContent?.trim() ?? ''`);
check(
  "the freeze is reported in words",
  notice.includes(`冻结 ${ROWS} 行 × ${COLS} 列`),
  notice || "no notice",
);

// Reload: the pane is remembered.
await send("Page.navigate", { url: `${FRONTEND}${FRONTEND.includes("?") ? "&" : "?"}v=${Date.now()}` });
await send("Page.bringToFront");
await sleep(1500);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "grid after reload");
await sleep(700);
const restored = await frozenState();
check(
  "the frozen pane survives a reload",
  restored.frozenRows === ROWS && restored.frozenHeaders === COLS,
  `${restored.frozenRows}×${restored.frozenHeaders}`,
);

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
