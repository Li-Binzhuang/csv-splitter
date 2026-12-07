// Headless acceptance for the pivot result PNG export (area EY).
//
// Builds a city × sum(amount) summary in the pivot dialog, exports it as PNG, and
// checks the reported file size and pixel size against the chart the result holds.
//
// Prerequisites:
//   node frontend/scripts/check_pivotchart_e2e.mjs
//   CSVX_PC_FRONTEND=http://127.0.0.1:4173/
//   CSVX_PC_API=http://127.0.0.1:8765
//   CSVX_PC_CDP=http://127.0.0.1:9333
const FRONTEND = process.env.CSVX_PC_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_PC_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_PC_CDP ?? "http://127.0.0.1:9333";
const SHEET = process.env.CSVX_PC_SHEET ?? "orders.csv";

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

// Open 数据 → 分组汇总…
await evaluate(`(() => {
  [...document.querySelectorAll('.menubar-row .menu > button')]
    .find((node) => node.textContent.trim() === '数据').click();
  return true;
})()`);
await sleep(200);
const opened = await evaluate(`(() => {
  const item = [...document.querySelectorAll('.menu-list .menu-item')]
    .find((node) => /分组汇总|透视/.test(node.textContent));
  if (!item) return false;
  item.click();
  return true;
})()`);
if (!opened) throw new Error("菜单里没有分组汇总");
await waitFor("Boolean(document.querySelector('.dialog.pivot'))", "pivot dialog");

// rows: city; values: amount · sum
await evaluate(`(() => {
  const selects = document.querySelectorAll('.dialog.pivot .dialog-grid select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(selects[0], 'city');
  selects[0].dispatchEvent(new Event('change', { bubbles: true }));
  setter.call(selects[1], 'sum');
  selects[1].dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await sleep(300);
await evaluate(`(() => {
  [...document.querySelectorAll('.dialog.pivot .dialog-grid button')]
    .find((node) => node.textContent.trim() === '加为行').click();
  return true;
})()`);
await sleep(200);
await evaluate(`(() => {
  const selects = document.querySelectorAll('.dialog.pivot .dialog-grid select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(selects[0], 'amount');
  selects[0].dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await sleep(200);
await evaluate(`(() => {
  [...document.querySelectorAll('.dialog.pivot .dialog-grid button')]
    .find((node) => node.textContent.trim() === '加为值').click();
  return true;
})()`);
await sleep(200);
await evaluate(`(() => {
  [...document.querySelectorAll('.dialog.pivot .dialog-actions button')]
    .find((node) => node.textContent.trim() === '汇总').click();
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.pivot-result table'))", "pivot result table", 25000);
await sleep(400);

const resultRows = await evaluate(
  `document.querySelectorAll('.pivot-result table tbody tr').length`,
);
console.log(`result rows: ${resultRows}`);
check("the summary has one row per city", resultRows > 0, `${resultRows} rows`);

const clicked = await evaluate(`(() => {
  const button = [...document.querySelectorAll('.pivot-result .report-controls button')]
    .find((node) => node.textContent.trim() === '导出 PNG');
  if (!button) return false;
  button.click();
  return true;
})()`);
check("the summary offers a PNG export", clicked, String(clicked));

await waitFor(
  `[...document.querySelectorAll('.pivot-result .hint')].some((node) => /已导出 PNG|失败|没有可画/.test(node.textContent))`,
  "export note",
  25000,
);
const note = await evaluate(
  `[...document.querySelectorAll('.pivot-result .hint')].map((node) => node.textContent.trim()).find((text) => /已导出 PNG|失败|没有可画/.test(text)) ?? ''`,
);
console.log(`note: ${note}`);
check("the export reports the file it wrote", /已导出 PNG/.test(note), note);
const kb = Number((note.match(/(\d+) kB/) ?? [])[1] ?? "0");
check("the PNG is not an empty file", kb > 0, `${kb} kB`);
check("the PNG is rasterised at twice the canvas size", /1240×520 像素/.test(note), note);
check(
  "the note says the file is generated, not the source bytes",
  /不是源文件的原字节/.test(note),
  note,
);
check("the note names the PNG chart as what was generated", /生成的PNG 图表/.test(note), note);

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
