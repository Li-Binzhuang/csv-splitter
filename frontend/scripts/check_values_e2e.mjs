// Headless acceptance for the value multi-select filter (area EW).
//
// Opens the filter dialog on one column, checks the checkbox list against
// /groupby, ticks two values, applies them, and verifies the resulting clause
// has exactly those two values in words and that the backend matches the same
// row count for the generated `col in a,b` filter.
//
// Prerequisites:
//   node frontend/scripts/check_values_e2e.mjs
//   CSVX_VALUES_FRONTEND=http://127.0.0.1:4173/
//   CSVX_VALUES_API=http://127.0.0.1:8765
//   CSVX_VALUES_CDP=http://127.0.0.1:9333
const FRONTEND = process.env.CSVX_VALUES_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_VALUES_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_VALUES_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("VALUES", "big.csv");
const COLUMN = process.env.CSVX_VALUES_COLUMN ?? "city";

import { fixtureSheet } from "./lib/fixture.mjs";

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
// Page.navigate to the URL the page already has does not reload the document; a fresh ?v= does, so the script always
// starts from the same state instead of inheriting whatever the previous stage left.
let navigateSeq = 0;
function freshUrl(url) {
  navigateSeq += 1;
  return `${url}${url.includes("?") ? "&" : "?"}v=${Date.now()}-${navigateSeq}`;
}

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

await send("Page.enable");
// A background tab receives no focus events; bring it forward before interacting.
await send("Page.bringToFront");
await send("Runtime.enable");
await send("Emulation.setDeviceMetricsOverride", {
  width: 1440,
  height: 900,
  deviceScaleFactor: 1,
  mobile: false,
});
await send("Page.navigate", { url: freshUrl(FRONTEND) });
await send("Page.bringToFront");
await sleep(1500);
await evaluate(`(() => {
  for (const key of Object.keys(localStorage)) if (key.startsWith('csvx.')) localStorage.removeItem(key);
  localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)});
  return true;
})()`);
await send("Page.navigate", { url: freshUrl(FRONTEND) });
await send("Page.bringToFront");
await sleep(1200);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual'))", "grid");

// Open the sheet under test (the start pick prefers big.csv).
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
await sleep(1200);
await evaluate(`(() => {
  if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click();
  return true;
})()`);
await waitFor(
  // The tab label can carry the unsaved-edits marker (「orders.csv · 已改 1」), so compare the path, not the whole label.
  // The label also contains the close glyph and sometimes the edit marker: `t.csv×`, `orders.csv · 已改 1×`.
  `(() => {
     const raw = document.querySelector('.work-tab.active [role="tab"]')?.textContent.trim() ?? '';
     return raw.replace(/[×✕]\\s*$/, '').split(' · ')[0].trim();
   })() === ${JSON.stringify(SHEET)}`,
  "sheet tab",
);

// Open the filter dialog and switch to the column under test.
await evaluate(`(() => {
  [...document.querySelectorAll('.quick-tools button.quick-tool')]
    .find((node) => node.textContent.trim() === '筛选').click();
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.dialog-backdrop'))", "filter dialog");
await evaluate(`(() => {
  const dialog = document.querySelector('.dialog-backdrop');
  const select = dialog.querySelectorAll('select')[0];
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(select, ${JSON.stringify(COLUMN)});
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await waitFor("document.querySelectorAll('.value-item').length > 0", "value list", 20000);

const listed = await evaluate(`(() => [...document.querySelectorAll('.value-item')].map((node) => ({
  value: node.querySelector('.value-text').textContent.trim(),
  count: node.querySelector('.value-count').textContent.trim(),
})))()`);
const grouped = await (
  await fetch(`${API}/groupby?path=${encodeURIComponent(SHEET)}&by=${COLUMN}&agg=${COLUMN}%3Acount&maxGroups=20&desc=1`)
).json();
const expectedValues = grouped.rows.map((row) => String(row[0])).filter((value) => value.trim() !== "").slice(0, 20);
console.log(`listed ${listed.length} value(s): ${listed.map((entry) => entry.value).join(", ")}`);
console.log(`groupby ${expectedValues.length}: ${expectedValues.join(", ")}`);

check(
  "the checkbox list is the column's own top values",
  listed.length === expectedValues.length && listed.every((entry, index) => entry.value === expectedValues[index]),
  `listed=${listed.length} expected=${expectedValues.length}`,
);
check(
  "each option shows how many rows hold it",
  listed.every((entry) => /^[0-9,]+$/.test(entry.count)),
  listed[0]?.count ?? "no count",
);

// Tick the first two values and apply.
const picked = expectedValues.slice(0, 2);
for (const index of [0, 1]) {
  await evaluate(`(() => {
    const boxes = [...document.querySelectorAll('.value-item input')];
    boxes[${index}].click();
    return true;
  })()`);
  await sleep(150);
}
const label = await evaluate(`(() => {
  const button = [...document.querySelectorAll('.value-actions button')].at(-1);
  return button.textContent.trim();
})()`);
check("the apply button counts the ticked values", label === "按选中值筛选（2）", label);

await evaluate(`(() => {
  [...document.querySelectorAll('.value-actions button')].at(-1).click();
  return true;
})()`);
await sleep(1500);
const dialogClosed = await evaluate("!document.querySelector('.dialog-backdrop')");
const notice = await evaluate(`document.querySelector('.notice')?.textContent?.trim() ?? ''`);
console.log(`notice: ${notice}`);
check(
  "applying closes the dialog and reports the filter in words",
  dialogClosed && /属于/.test(notice) && picked.every((value) => notice.includes(value)),
  notice || "no notice",
);

// The backend must match exactly the rows counted for the ticked values.
const clause = `${COLUMN} in ${picked.join(",")}`;
const filtered = await (await fetch(`${API}/filter?path=${encodeURIComponent(SHEET)}&where=${encodeURIComponent(clause)}&limit=1`)).json();
const counted = grouped.rows
  .filter((row) => picked.includes(String(row[0])))
  .reduce((sum, row) => sum + Number(row[1]), 0);
check(
  "the generated list clause matches exactly the ticked rows",
  Number(filtered.matched) === counted && counted > 0,
  `matched=${filtered.matched} groupby=${counted}`,
);

const chip = await evaluate(`(() => {
  document.querySelector('.quick-tools button.quick-tool');
  const drawerButton = [...document.querySelectorAll('.menubar-row .menu > button')];
  return null;
})()`);
void chip;

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
