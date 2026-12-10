// Headless acceptance for the chart data table (area FD).
//
// Opens a sheet with a chart, turns the data table on, and checks that the table
// under the chart has one row per data point that `/chart` returned.
//
// Prerequisites:
//   node frontend/scripts/check_charttable_e2e.mjs
//   CSVX_CT_FRONTEND=http://127.0.0.1:4173/
//   CSVX_CT_API=http://127.0.0.1:8765
//   CSVX_CT_CDP=http://127.0.0.1:9333
const FRONTEND = process.env.CSVX_CT_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_CT_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_CT_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("CT", "orders.csv");
const CHART = { x: "city", y: "amount", agg: "sum", kind: "bar" };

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
await sleep(1200);
await evaluate(`(() => {
  if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click();
  return true;
})()`);

// Seed one chart for this sheet, then reload so the board reads it.
await evaluate(`(() => {
  const spec = ${JSON.stringify({
    id: "ct-e2e",
    title: "按城市汇总金额",
    xTitle: "city",
    yTitle: "amount:sum",
    x: CHART.x,
    y: CHART.y,
    agg: CHART.agg,
    kind: CHART.kind,
    theme: "default",
    labels: true,
    legend: true,
  })};
  localStorage.setItem('csvx.charts.v1:${SHEET}', JSON.stringify([spec]));
  return true;
})()`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1600);
await waitFor("Boolean(document.querySelector('.chart-card svg'))", "chart card", 25000);

const before = await evaluate("document.querySelectorAll('.chart-data-table').length");
check("the table is off by default", before === 0, `${before} tables`);

// Flip the toggle.
const toggled = await evaluate(`(() => {
  const button = [...document.querySelectorAll('.chart-board-actions button, .chart-board button')]
    .find((node) => node.textContent.trim() === '显示数据表');
  if (!button) return false;
  button.click();
  return true;
})()`);
if (!toggled) {
  // Fall back to any button whose label mentions 数据表.
  await evaluate(`(() => {
    const button = [...document.querySelectorAll('button')]
      .find((node) => node.textContent.trim() === '显示数据表');
    button?.click();
    return true;
  })()`);
}
await waitFor("document.querySelectorAll('.chart-data-table tbody tr').length > 0", "data table rows", 20000);

const table = await evaluate(`(() => {
  const node = document.querySelector('.chart-data-table');
  const rows = [...node.querySelectorAll('tbody tr')];
  return {
    count: rows.length,
    declared: Number(node.getAttribute('data-chart-rows')),
    first: rows[0]?.children[0]?.textContent?.trim() ?? "",
    share: rows[0]?.children[2]?.textContent?.trim() ?? "",
    headers: [...node.querySelectorAll('thead th')].map((th) => th.textContent.trim()),
  };
})()`);

const api = await (
  await fetch(
    `${API}/chart?path=${encodeURIComponent(SHEET)}&x=${CHART.x}&y=${CHART.y}%3A${CHART.agg}&type=${CHART.kind}`,
  )
).json();
const points = Math.min(
  (api.categories ?? []).length,
  (api.series?.[0]?.points ?? []).length,
  12,
);
console.log(`table rows=${table.count} declared=${table.declared} chart points=${points} headers=${table.headers.join("|")}`);
check(
  "the table has one row per chart point",
  table.count === points && points > 0,
  `${table.count} vs ${points}`,
);
check("the declared row count matches the rendered rows", table.declared === table.count, `${table.declared}`);
check("the first row is the first category the chart drew", table.first === (api.categories[0] ?? ""), table.first);
check("the share column is a percentage", /%$/.test(table.share), table.share);

// Toggling off hides it again and remembers the choice.
await evaluate(`(() => {
  const button = [...document.querySelectorAll('button')]
    .find((node) => node.textContent.trim() === '隐藏数据表');
  button?.click();
  return true;
})()`);
await sleep(400);
const afterOff = await evaluate("document.querySelectorAll('.chart-data-table').length");
const stored = await evaluate("localStorage.getItem('csvx.charttable.v1')");
check(
  "turning it off hides the table and stores the choice",
  afterOff === 0 && stored === "off",
  `${afterOff} tables, stored=${stored}`,
);

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
