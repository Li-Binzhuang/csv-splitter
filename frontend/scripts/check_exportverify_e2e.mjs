// Opt-in 「导出后校验」 (UI_REACH 甲堆 #6).
//
// Unchecked must leave the old export path alone: the CSV link behaves as before and no
// result block appears. Checked must export the file, then run the real split→merge→byte
// compare and print two lines: where the file went, and whether the round-trip matched.
//
//   CSVX_EV_FRONTEND=http://127.0.0.1:4173/ CSVX_EV_API=http://127.0.0.1:8808
//   CSVX_EV_CDP=http://127.0.0.1:9333 node frontend/scripts/check_exportverify_e2e.mjs
const FRONTEND = process.env.CSVX_EV_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_EV_API ?? "http://127.0.0.1:8808";
const CDP = process.env.CSVX_EV_CDP ?? "http://127.0.0.1:9333";
import { fixtureSheet } from "./lib/fixture.mjs";

const SHEET = fixtureSheet("EV");

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const assertions = [];
function check(label, ok, detail = "") {
  assertions.push({ label, ok: Boolean(ok) });
  console.log(`${ok ? "ok  " : "FAIL"} ${label}${detail ? ` — ${detail}` : ""}`);
}

async function connect() {
  for (let attempt = 0; attempt < 40; attempt += 1) {
    try {
      const page = (await (await fetch(`${CDP}/json/list`)).json()).find((item) => item.type === "page");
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
  ws.send(JSON.stringify({ id, method, params }));
  return new Promise((resolve, reject) => pending.set(id, { resolve, reject }));
}
async function evaluate(expression) {
  const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
  return result.result.value;
}
async function waitFor(expression, label, timeoutMs = 20000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (await evaluate(expression)) return true;
    await sleep(150);
  }
  throw new Error(`timeout waiting for ${label}`);
}
const clickButton = (text) => `(() => {
  const b = [...document.querySelectorAll('button')].find(x => x.textContent.trim().includes(${JSON.stringify(text)}));
  b?.click();
  return b ? 1 : 0;
})()`;

await send("Page.enable");
await send("Runtime.enable");
await send("Network.enable");
await send("Network.setCacheDisabled", { cacheDisabled: true });
await send("Emulation.setDeviceMetricsOverride", { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });
await send("Page.navigate", { url: `${FRONTEND}?v=${Date.now()}` });
await sleep(600);
await evaluate(`localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)})`);
await send("Page.navigate", { url: `${FRONTEND}?v=${Date.now()}` });
await send("Page.bringToFront");
await waitFor("Boolean(document.querySelector('.grid-wrap'))", "the grid");
await evaluate(`(() => { const b=[...document.querySelectorAll('button, li, a')].find(x=>x.textContent.includes(${JSON.stringify(SHEET)})); b?.click(); return 1; })()`);
await waitFor("Boolean(document.querySelector('th[data-column]'))", "the sheet");
await evaluate(clickButton("文件"));
await waitFor("Boolean(document.querySelector('.menu-panel, .menu-list, .context-menu')) || [...document.querySelectorAll('button')].some(b => b.textContent.includes('导出列'))", "the file menu");
await evaluate(clickButton("导出列"));
await waitFor("Boolean(document.querySelector('#export-columns-dialog-title'))", "the export dialog");

const checkbox = "input[aria-label=\"导出后校验\"]";
check("the checkbox is off by default", (await evaluate(`document.querySelector(${JSON.stringify(checkbox)})?.checked`)) === false);
// Unchecked: the CSV link is untouched. It may start a download, but no verify block may appear.
await evaluate(`(() => { const a=[...document.querySelectorAll('#export-columns-dialog-title')].length; const links=[...document.querySelectorAll('.report-controls a')]; links[0]?.click(); return 1; })()`);
await sleep(700);
check("unchecked export adds no verification line", (await evaluate("Boolean(document.querySelector('.export-verify-result'))")) === false);

await evaluate(`(() => { const i=document.querySelector(${JSON.stringify(checkbox)}); i.click(); return i.checked; })()`);
check("the checkbox can be ticked", (await evaluate(`document.querySelector(${JSON.stringify(checkbox)}).checked`)) === true);
await evaluate(`(() => { const links=[...document.querySelectorAll('.report-controls a')]; links[0]?.click(); return 1; })()`);
await waitFor("document.querySelector('.export-verify-result')?.innerText.includes('校验通过')", "the finished verification", 30000);
const text = await evaluate("document.querySelector('.export-verify-result')?.innerText ?? ''");
check("the first line still says where the file went", /已导出/.test(text) && /在浏览器的下载文件夹/.test(text), text.split("\n")[0]);
check("the second line is a real verification result", /校验通过/.test(text) && /逐字节相同/.test(text), text.split("\n")[1] ?? "");
check("the result carries a row count", /（\d+ 行）/u.test(text), text.match(/（\d+ 行）/)?.[0] ?? "");

ws.close();
const failed = assertions.filter((entry) => !entry.ok);
console.log(`${failed.length === 0 ? "exportverify-e2e=ok" : "exportverify-e2e=failed"} ${assertions.length - failed.length}/${assertions.length}`);
if (failed.length > 0) process.exitCode = 1;
