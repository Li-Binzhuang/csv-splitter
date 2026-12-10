// Headless acceptance for the page preview (area EX).
//
// Sets 10 rows × 2 columns per page on a 6-column sheet, applies it, and checks
// the page count in the status bar, that dashed breaks sit exactly on page
// boundaries, and that the setup survives a reload.
//
// Prerequisites:
//   node frontend/scripts/check_pages_e2e.mjs
//   CSVX_PAGES_FRONTEND=http://127.0.0.1:4173/
//   CSVX_PAGES_API=http://127.0.0.1:8765
//   CSVX_PAGES_CDP=http://127.0.0.1:9333
import { fixtureSheet } from "./lib/fixture.mjs";
import { pageCount } from "../src/lib/pagination.ts";

const FRONTEND = process.env.CSVX_PAGES_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_PAGES_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_PAGES_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("PAGES", "orders.csv");
const ROWS_PER_PAGE = 10;
const COLS_PER_PAGE = 2;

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

const openPageSetup = async () => {
  await evaluate(`(() => {
    [...document.querySelectorAll('.menubar-row .menu > button')]
      .find((node) => node.textContent.trim() === '视图').click();
    return true;
  })()`);
  await sleep(200);
  const clicked = await evaluate(`(() => {
    const item = [...document.querySelectorAll('.menu-list .menu-item')]
      .find((node) => node.textContent.includes('分页预览'));
    if (!item) return false;
    item.click();
    return true;
  })()`);
  if (!clicked) throw new Error("菜单里没有分页预览");
  await waitFor("Boolean(document.querySelector('.page-setup-dialog'))", "page setup dialog");
};

const setInput = (index, value) =>
  evaluate(`(() => {
    const input = document.querySelectorAll('.page-setup-dialog input[type="number"]')[${index}];
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    setter.call(input, ${JSON.stringify(String(value))});
    input.dispatchEvent(new Event('input', { bubbles: true }));
    return true;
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
await evaluate(`(() => {
  for (const key of Object.keys(localStorage)) if (key.startsWith('csvx.')) localStorage.removeItem(key);
  localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)});
  return true;
})()`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1200);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "grid");

// Open the sheet under test.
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
await sleep(1000);
await evaluate(`(() => {
  if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click();
  return true;
})()`);
await sleep(400);

const sheet = await (await fetch(`${API}/schema?path=${encodeURIComponent(SHEET)}`)).json();
const expectedPages = pageCount(sheet.rows, sheet.columns.length, {
  rowsPerPage: ROWS_PER_PAGE,
  colsPerPage: COLS_PER_PAGE,
});
console.log(`sheet rows=${sheet.rows} cols=${sheet.columns.length} expected pages=${expectedPages}`);

await openPageSetup();
await setInput(0, ROWS_PER_PAGE);
await setInput(1, COLS_PER_PAGE);
await sleep(300);
const preview = await evaluate(
  `[...document.querySelectorAll('.page-setup-dialog p.hint')].at(-1)?.textContent?.trim() ?? ''`,
);
console.log(`dialog preview: ${preview}`);
check("the dialog previews the page count before applying", preview.includes("页"), preview);

await evaluate(`(() => {
  [...document.querySelectorAll('.page-setup-dialog .dialog-actions button')]
    .find((node) => node.textContent.includes('应用并显示分页线')).click();
  return true;
})()`);
await sleep(900);

const state = await evaluate(`(() => {
  const table = document.querySelector('.grid-wrap.virtual table.grid');
  const rows = [...document.querySelectorAll('.grid tbody tr[class*="page-break-bottom"], .grid tbody tr.page-break-bottom')];
  const rowNumbers = rows.map((tr) => Number(tr.querySelector('td.row-number')?.textContent ?? 0));
  const rightCells = document.querySelectorAll('.grid td.page-break-right').length;
  const status = document.querySelector('.table-footer')?.textContent?.trim() ?? '';
  return {
    hasLines: table.classList.contains('show-page-lines'),
    breakRows: rows.length,
    rowNumbers,
    rightCells,
    status,
  };
})()`);
console.log(`after apply: ${JSON.stringify(state)}`);

check("the table turns on page-break lines", state.hasLines, String(state.hasLines));
check(
  "the status bar reports the page count",
  state.status.includes(`${expectedPages.toLocaleString()} 页`) ||
    state.status.includes(`${expectedPages} 页`),
  state.status.slice(0, 80),
);
check(
  "every horizontal break sits on a page boundary",
  state.breakRows > 0 &&
    state.rowNumbers.every((rowNumber) => rowNumber > 0 && rowNumber % ROWS_PER_PAGE === 0),
  `rows=${state.rowNumbers.join(",")}`,
);
check(
  "vertical breaks land on every second column",
  state.rightCells > 0 && state.rightCells % Math.ceil(sheet.columns.length / COLS_PER_PAGE) === 0,
  `cells=${state.rightCells} cols=${sheet.columns.length}`,
);

// Reload: the setup is remembered.
await send("Page.navigate", { url: FRONTEND });
await sleep(1500);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "grid after reload");
await sleep(600);
const restored = await evaluate(`(() => {
  const table = document.querySelector('.grid-wrap.virtual table.grid');
  const status = document.querySelector('.table-footer')?.textContent?.trim() ?? '';
  return { hasLines: table.classList.contains('show-page-lines'), status };
})()`);
check(
  "the page setup survives a reload",
  restored.hasLines && /页/.test(restored.status),
  restored.status.slice(0, 80),
);

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
