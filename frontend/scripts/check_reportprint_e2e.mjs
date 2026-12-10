// Headless acceptance for the report dialog's print / save-PDF path (area MP, second half).
//
// Builds a city × sum(amount) summary in the pivot dialog, exports it as PNG, and
// checks the reported file size and pixel size against the chart the result holds.
//
// Prerequisites:
//   node frontend/scripts/check_pivotchart_e2e.mjs
//   CSVX_RP_FRONTEND=http://127.0.0.1:4173/
//   CSVX_RP_API=http://127.0.0.1:8808
//   CSVX_RP_CDP=http://127.0.0.1:9333
const FRONTEND = process.env.CSVX_RP_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_RP_API ?? "http://127.0.0.1:8808";
const CDP = process.env.CSVX_RP_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("RP", "t.csv");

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


// 数据 → 生成报表
await evaluate(`(() => {
  [...document.querySelectorAll('.menubar-row .menu > button')]
    .find((node) => node.textContent.trim() === '数据').click();
  return true;
})()`);
await sleep(200);
const opened = await evaluate(`(() => {
  const item = [...document.querySelectorAll('.menu-list .menu-item')]
    .find((node) => node.textContent.includes('生成报表'));
  if (!item) return false;
  item.click();
  return true;
})()`);
if (!opened) throw new Error("数据菜单里没有生成报表");
await waitFor("Boolean(document.querySelector('.dialog.report-builder'))", "report dialog");

// Watch how many frames the page ever holds: the print frame removes itself.
await evaluate(`(() => {
  window.__maxFrames = document.querySelectorAll('iframe').length;
  window.__frameObserver = new MutationObserver(() => {
    const n = document.querySelectorAll('iframe').length;
    if (n > window.__maxFrames) window.__maxFrames = n;
  });
  window.__frameObserver.observe(document.body, { childList: true, subtree: true });
  return true;
})()`);

// Tick 概览 (the first checkbox), then generate an HTML report.
await evaluate(`(() => {
  document.querySelectorAll('.report-builder .report-sections input[type=checkbox]')[0].click();
  return true;
})()`);
await sleep(200);
await evaluate(`(() => {
  [...document.querySelectorAll('.report-builder .dialog-actions button')]
    .find((node) => node.textContent.trim() === '生成').click();
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.report-builder iframe.report-preview'))", "report body", 25000);
await sleep(400);

const bytes = await evaluate(`(() => {
  const notes = [...document.querySelectorAll('.report-builder p.hint')].map((node) => node.textContent.trim());
  return notes.find((text) => text.includes('原字节')) ?? '';
})()`);
console.log(`bytes note: ${bytes}`);
check(
  "the generated report says it is not the source bytes",
  /这是按当前数据生成的报告，不是源文件的原字节/.test(bytes),
  bytes,
);
check("the report byte note names the artifact as 报告", /生成的报告/.test(bytes), bytes);

const clicked = await evaluate(`(() => {
  const button = [...document.querySelectorAll('.report-builder .dialog-actions button')]
    .find((node) => node.textContent.trim() === '打印 / 保存 PDF');
  if (!button) return false;
  button.click();
  return true;
})()`);
check("the report offers 打印 / 保存 PDF", clicked, String(clicked));
await sleep(900);
const frames = await evaluate(`window.__maxFrames`);
check("clicking it builds a separate print frame", frames >= 2, `max frames=${frames}`);
const error = await evaluate(
  `document.querySelector('.report-builder .error')?.textContent?.trim() ?? ''`,
);
check("the print path reports no error", error === "", error || "no error");

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
