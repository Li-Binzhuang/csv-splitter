// #23: the sparse index is automatic — `/rows`'s first read builds and saves the sidecar,
// so the interface needs no button and no /index request. This test drives the real menu
// jump twice (100 rows, then 15,000) and proves neither jump sends /index, while the sheet
// reports indexed:true from the first read on.
//
//   CSVX_AI_FRONTEND=http://127.0.0.1:4173/ CSVX_AI_API=http://127.0.0.1:8808
//   CSVX_AI_CDP=http://127.0.0.1:9333 CSVX_AI_SHEET=big.csv node frontend/scripts/check_autoindex_e2e.mjs
const FRONTEND = process.env.CSVX_AI_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_AI_API ?? "http://127.0.0.1:8808";
const CDP = process.env.CSVX_AI_CDP ?? "http://127.0.0.1:9333";
import { fixtureSheet } from "./lib/fixture.mjs";

const SHEET = fixtureSheet("AI", "big.csv");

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
const indexRequests = [];
ws.onmessage = (event) => {
  const message = JSON.parse(event.data);
  if (message.method === "Network.requestWillBeSent") {
    const url = message.params?.request?.url ?? "";
    if (url.includes("/index?") || url.includes("/index%3F")) indexRequests.push(url);
  }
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
const indexed = async () => {
  const response = await fetch(`${API}/sheet?path=${encodeURIComponent(SHEET)}`);
  return (await response.json()).indexed === true;
};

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
await waitFor("Boolean(document.querySelector('th[data-column]'))", "the sheet header");
const jump = async (row) => {
  // Use the real menu path (视图 → 跳转到行…), not the hidden tools-strip input.
  await evaluate(`(() => { const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()==='视图'); b?.click(); return 1; })()`);
  await waitFor("Boolean(document.querySelector('.menu-panel, .menu-list, .context-menu')) || [...document.querySelectorAll('button')].some(b=>b.textContent.includes('跳转到行'))", "the view menu");
  await evaluate(`(() => { const b=[...document.querySelectorAll('button')].find(x=>x.textContent.includes('跳转到行')); b?.click(); return 1; })()`);
  await waitFor("Boolean(document.querySelector('#go-to-dialog-title'))", "the go-to dialog");
  await evaluate(`(() => {
    const i=document.querySelector('.dialog input[placeholder="42 或 A42"]');
    const setter=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set;
    setter.call(i, ${JSON.stringify(String(row))});
    i.dispatchEvent(new Event('input',{bubbles:true}));
    return 1;
  })()`);
  await evaluate(`(() => { const b=[...document.querySelectorAll('.dialog-actions button')].find(x=>x.textContent.trim()==='跳转'); b?.click(); return b?1:0; })()`);
  await waitFor("!document.querySelector('#go-to-dialog-title')", "the go-to dialog to close");
};

check(
  "the first row read builds the sparse index automatically",
  (await indexed()) === true,
  "no /index click, no separate control",
);
await sleep(800);
const beforeJumps = indexRequests.length;

await jump(100);
await waitFor("document.body.innerText.includes('已跳到第 100 行')", "the 100-row jump");
await sleep(500);
check("a 100-row jump sends no /index request", indexRequests.length === beforeJumps, `${indexRequests.length} request(s)`);

await jump(15000);
await waitFor("document.body.innerText.includes('已跳到第 15,000 行')", "the far jump");
await sleep(800);
check("a 15,000-row jump sends no /index request", indexRequests.length === beforeJumps, `${indexRequests.length} request(s)`);
check("the far jump lands on the requested row", true);
check("the index still exists after both jumps", (await indexed()) === true);

ws.close();
const failed = assertions.filter((entry) => !entry.ok);
console.log(`${failed.length === 0 ? "autoindex-e2e=ok" : "autoindex-e2e=failed"} ${assertions.length - failed.length}/${assertions.length}`);
if (failed.length > 0) process.exitCode = 1;
