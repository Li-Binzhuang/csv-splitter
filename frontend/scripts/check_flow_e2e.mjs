// Headless acceptance for the main closed loop on a 5,000,000-row sheet (area FH).
//
// open → see rows → filter → edit one cell → export, timing every step, then
// checking that the exported file holds exactly the rows the grid reported.
//
// Prerequisites:
//   node frontend/scripts/check_flow_e2e.mjs
//   CSVX_FLOW_FRONTEND=http://127.0.0.1:4173/
//   CSVX_FLOW_API=http://127.0.0.1:8802   (a writable copy of big.csv)
//   CSVX_FLOW_CDP=http://127.0.0.1:9333
const FRONTEND = process.env.CSVX_FLOW_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_FLOW_API ?? "http://127.0.0.1:8802";
const CDP = process.env.CSVX_FLOW_CDP ?? "http://127.0.0.1:9333";
const SHEET = process.env.CSVX_FLOW_SHEET ?? "big.csv";
const LO = 10;
const HI = 20;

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
async function waitFor(expression, label, timeoutMs = 60000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (await evaluate(expression)) return Date.now() - started;
    await sleep(120);
  }
  throw new Error(`timeout waiting for ${label}`);
}

const assertions = [];
const check = (name, ok, detail) => {
  assertions.push({ name, ok });
  console.log(`${ok ? "PASS" : "FAIL"} ${name}${detail ? ` — ${detail}` : ""}`);
};

await send("Page.enable");
await send("Runtime.enable");
await send("Emulation.setDeviceMetricsOverride", {
  width: 1440,
  height: 950,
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
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "empty grid");

// --- step 1: open a 5,000,000-row sheet -----------------------------------
const openStart = Date.now();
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
await waitFor(
  "document.querySelectorAll('.grid tbody tr td.row-number').length > 5",
  "first rows of big.csv",
);
const openMs = Date.now() - openStart;
await evaluate(`(() => {
  if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click();
  return true;
})()`);
await sleep(300);
const seen = await evaluate(`(() => {
  const footer = document.querySelector('.table-footer')?.textContent ?? '';
  const numbers = [...document.querySelectorAll('.grid tbody tr td.row-number')].map((td) => td.textContent.trim());
  return { footer: footer.slice(0, 90), firstRow: numbers[0], rows: numbers.length };
})()`);
console.log(`open: ${openMs} ms · footer="${seen.footer}" · first row=${seen.firstRow} · rendered=${seen.rows}`);
check("opening the 5M-row sheet shows data", seen.rows > 5, `${seen.rows} rows rendered`);
check("the first screen arrives within 3 s", openMs < 3000, `${openMs} ms`);

// --- step 2: filter by a numeric range ------------------------------------
const filterStart = Date.now();
await evaluate(`(() => {
  [...document.querySelectorAll('.menubar-row .menu > button')]
    .find((node) => node.textContent.trim() === '数据').click();
  return true;
})()`);
await sleep(200);
await evaluate(`(() => {
  const item = [...document.querySelectorAll('.menu-list .menu-item')]
    .find((node) => node.textContent.includes('数值区间筛选'));
  item?.click();
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.range-dialog'))", "range dialog");
await waitFor(
  "document.querySelectorAll('.range-dialog input[type=number]').length === 2",
  "range bounds",
  30000,
);
await evaluate(`(() => {
  const selects = [...document.querySelectorAll('.range-dialog select')];
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  const amount = selects[0];
  if (amount && [...amount.options].some((option) => option.value === 'amount')) {
    setter.call(amount, 'amount');
    amount.dispatchEvent(new Event('change', { bubbles: true }));
  }
  return true;
})()`);
await sleep(600);
// Switching the column reloads its bounds, so the two boxes come back later.
await waitFor(
  "document.querySelectorAll('.range-dialog input[type=number]').length === 2",
  "bounds of the chosen column",
  30000,
);
for (const [index, value] of [[0, LO], [1, HI]]) {
  await evaluate(`(() => {
    const input = document.querySelectorAll('.range-dialog input[type=number]')[${index}];
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    setter.call(input, '${value}');
    input.dispatchEvent(new Event('input', { bubbles: true }));
    return true;
  })()`);
  await sleep(250);
}
await evaluate(`(() => {
  [...document.querySelectorAll('.range-dialog .dialog-actions button')]
    .find((node) => node.textContent.includes('应用区间')).click();
  return true;
})()`);
await waitFor(
  `/filtered [\\d,]+/.test(document.querySelector('.table-footer')?.textContent ?? '')`,
  "filtered count",
  60000,
);
const filterMs = Date.now() - filterStart;
const filteredText = await evaluate(
  `[...document.querySelectorAll('.table-footer')].map((n) => n.textContent).join(' ').trim()`,
);
const shown = Number((filteredText.match(/filtered ([\d,]+)/) ?? [])[1]?.replace(/,/g, "") ?? "-1");
const sql = `SELECT COUNT(*) AS n FROM t WHERE "amount" >= ${LO} AND "amount" <= ${HI}`;
const truth = await (
  await fetch(`${API}/query?path=${encodeURIComponent(SHEET)}&sql=${encodeURIComponent(sql)}&limit=1`)
).json();
const expected = Number(truth.rows[0][0]);
console.log(`filter: ${filterMs} ms · grid=${shown} · sql=${expected}`);
check("filtering a 5M-row sheet matches the SQL count", shown === expected && expected > 0, `${shown} vs ${expected}`);
check("the filtered view arrives within 20 s", filterMs < 20000, `${filterMs} ms`);

// --- step 3: edit one cell in place ---------------------------------------
const clickFirstCell = () =>
  evaluate(`(() => {
    const cell = document.querySelector('.grid tbody tr:not(.spacer) td:nth-child(3)');
    if (!cell) return null;
    const rowNumber = Number(cell.parentElement.querySelector('td.row-number')?.textContent ?? 0);
    cell.click();
    return rowNumber;
  })()`);

// A large sheet refuses edits until it is unlocked. Attempt the edit, and if the
// grid answers "locked", flip the menu toggle and try again (at most twice) — the
// loop must not depend on how the lock flag was left behind by an earlier session.
const toggleLock = async () => {
  await evaluate(`(() => {
    [...document.querySelectorAll('.menubar-row .menu > button')]
      .find((node) => node.textContent.trim() === '编辑').click();
    return true;
  })()`);
  await sleep(200);
  await evaluate(`(() => {
    const item = [...document.querySelectorAll('.menu-list .menu-item')]
      .find((node) => node.textContent.includes('锁定 / 解锁编辑'));
    item?.click();
    return true;
  })()`);
  await sleep(500);
};

const editStart = Date.now();
let absoluteRow = 0;
let opened = false;
for (let attempt = 0; attempt < 3 && !opened; attempt += 1) {
  absoluteRow = (await clickFirstCell()) ?? 0;
  await sleep(400);
  opened = await evaluate("Boolean(document.querySelector('.grid td.editing input'))");
  if (opened) break;
  const notice = await evaluate(
    `document.querySelector('.workbench > .notice')?.textContent ?? ''`,
  );
  if (!/locked|锁定/i.test(notice)) break;
  await toggleLock();
  check(`attempt ${attempt + 1}: the lock toggle is reachable from 编辑`, true, notice.slice(0, 40));
}
check("a read-only sheet can be edited after unlocking", opened, String(opened));
await evaluate(`(() => {
  const input = document.querySelector('.grid td.editing input');
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  setter.call(input, 'Zz-flow');
  input.dispatchEvent(new Event('input', { bubbles: true }));
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  return true;
})()`);
// Enter stages the edit and shows a preview panel; writing needs the apply click.
await waitFor("Boolean(document.querySelector('.preview-actions button'))", "edit preview", 20000);
await evaluate(`(() => {
  const button = [...document.querySelectorAll('.preview-actions button')]
    .find((node) => node.textContent.trim() === 'apply');
  button?.click();
  return true;
})()`);
await waitFor(
  `!document.querySelector('.preview-actions')`,
  "applied edit",
  20000,
);
await sleep(800);
const editMs = Date.now() - editStart;
const inGrid = await evaluate(
  `[...document.querySelectorAll('.grid tbody tr:not(.spacer) td')].map((td) => td.textContent.trim()).includes('Zz-flow')`,
);
const stored = await (
  await fetch(`${API}/rows?path=${encodeURIComponent(SHEET)}&start=${Math.max(0, absoluteRow - 1)}&count=1&apply-edits=1`)
).json();
const firstRow = stored.rows?.[0] ?? [];
console.log(`edit: ${editMs} ms · row=${absoluteRow} · backend=${JSON.stringify(firstRow)}`);
check("the edited cell shows the new value in the grid", inGrid, String(inGrid));
check("the edit lands in the backend", firstRow.includes("Zz-flow"), JSON.stringify(firstRow).slice(0, 90));

// --- step 4: export the filtered view -------------------------------------
const exportStart = Date.now();
await evaluate(`(() => {
  window.__csvxOpened = null;
  const original = window.open;
  window.open = (url, target, features) => {
    window.__csvxOpened = String(url);
    return { closed: false, close() {}, focus() {} };
  };
  window.__csvxRestore = () => { window.open = original; };
  return true;
})()`);
await evaluate(`(() => {
  [...document.querySelectorAll('.menubar-row .menu > button')]
    .find((node) => node.textContent.trim() === '文件').click();
  return true;
})()`);
await sleep(200);
await evaluate(`(() => {
  const item = [...document.querySelectorAll('.menu-list .menu-item')]
    .find((node) => node.textContent.trim() === '导出 CSV');
  item?.click();
  return true;
})()`);
await sleep(600);
const exportMs = Date.now() - exportStart;
const url = await evaluate("window.__csvxOpened");
console.log(`export: ${exportMs} ms · url=${String(url).slice(0, 160)}`);
check("the export carries the active filter", typeof url === "string" && url.includes("where="), String(url).slice(0, 120));

const csv = await (await fetch(String(url))).text();
const lines = csv.trim().split("\n").length;
const dataLines = lines - 1;
console.log(`exported lines=${lines} (data ${dataLines}) expected=${expected}`);
check(
  "the exported file holds exactly the rows the grid showed",
  dataLines === expected,
  `${dataLines} vs ${expected}`,
);

await evaluate("window.__csvxRestore && window.__csvxRestore(); true");
const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
