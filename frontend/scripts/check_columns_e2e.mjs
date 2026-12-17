// Headless acceptance for column rename / drop in the header (UI_REACH #9).
//
// Both write the same journal as cell edits, so the toolbar's undo is the only undo path.
// This script renames inline, drops with the inline confirmation, and proves undo brings
// the column back **with its data** — the part a "button exists" test cannot see.
//
//   node frontend/scripts/e2e_stack.mjs up
//   CSVX_COL_FRONTEND=http://127.0.0.1:4173/ CSVX_COL_API=http://127.0.0.1:8808
//   CSVX_COL_CDP=http://127.0.0.1:9333 node frontend/scripts/check_columns_e2e.mjs
const FRONTEND = process.env.CSVX_COL_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_COL_API ?? "http://127.0.0.1:8808";
const CDP = process.env.CSVX_COL_CDP ?? "http://127.0.0.1:9333";

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const assertions = [];
function check(label, ok, detail = "") {
  assertions.push({ label, ok: Boolean(ok) });
  console.log(`${ok ? "ok  " : "FAIL"} ${label}${detail ? ` — ${detail}` : ""}`);
}

async function connect() {
  for (let attempt = 0; attempt < 40; attempt += 1) {
    try {
      const page = await (await fetch(`${CDP}/json/list`)).json();
      const target = page.find((item) => item.type === "page");
      if (target) {
        const socket = new WebSocket(target.webSocketDebuggerUrl);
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
async function waitFor(expression, label, timeoutMs = 15000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (await evaluate(expression)) return true;
    await sleep(150);
  }
  throw new Error(`timeout waiting for ${label}`);
}
async function pressEnter() {
  await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
  await send("Input.dispatchKeyEvent", { type: "keyUp", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
}
async function rightClick(selector) {
  await evaluate(`(() => {
    const el = document.querySelector(${JSON.stringify(selector)});
    if (!el) return false;
    const box = el.getBoundingClientRect();
    el.dispatchEvent(new MouseEvent('contextmenu', {
      bubbles: true, cancelable: true, view: window,
      clientX: box.left + 10, clientY: box.top + 10,
    }));
    return true;
  })()`);
}

await send("Page.enable");
await send("Runtime.enable");
await send("Network.enable");
await send("Network.setCacheDisabled", { cacheDisabled: true });
await send("Emulation.setDeviceMetricsOverride", { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });

// A fresh page, then point it at the stack's serve.
await send("Page.navigate", { url: `${FRONTEND}${FRONTEND.includes("?") ? "&" : "?"}v=${Date.now()}` });
await sleep(600);
await evaluate(`localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)})`);
await send("Page.navigate", { url: `${FRONTEND}${FRONTEND.includes("?") ? "&" : "?"}v=${Date.now()}` });
await send("Page.bringToFront");
await waitFor("Boolean(document.querySelector('.grid-wrap'))", "the grid");
await evaluate(`(() => { const b=[...document.querySelectorAll('button, li, a')].find(x=>/t\\.csv/.test(x.textContent)); b?.click(); return 1; })()`);
await waitFor("document.querySelectorAll('th[data-column]').length >= 2", "the header");
// The stack's fixture decides the column names and count; pick them from the DOM instead of hardcoding.
const headers = await evaluate("[...document.querySelectorAll('th[data-column]')].map(th => th.dataset.column)");
const renameFrom = headers[1];
const renameTo = "town";
const dropName = headers[headers.length - 1];
const dropIndex = headers.length - 1;
const beforeDrop = await evaluate(`document.querySelector('#cell-r0-c${dropIndex}')?.innerText ?? ''`);

// Rename inline: right-click → 重命名 → edit → Enter.
await rightClick(`th[data-column="${renameFrom}"]`);
await waitFor("Boolean(document.querySelector('.column-menu'))", "the header menu");
await evaluate(`(() => { const b=[...document.querySelectorAll('.column-menu button')].find(x=>/重命名这一列/.test(x.textContent)); b?.click(); return 1; })()`);
await waitFor("Boolean(document.querySelector('.column-rename'))", "the inline name editor");
await evaluate("document.querySelector('.column-rename').select()");
await send("Input.insertText", { text: "town" });
await pressEnter();
await waitFor(`Boolean(document.querySelector('th[data-column="${renameTo}"]'))`, "the renamed header");
check("renaming a column is inline and reaches the table", true);
check("the rename is announced as undoable", await evaluate("document.body.innerText.includes('可撤销')"));

// Undo, using the toolbar button (same journal as the CLI).
await evaluate(`(() => { const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()==='撤销'); b?.click(); return 1; })()`);
await waitFor(`Boolean(document.querySelector('th[data-column="${renameFrom}"]'))`, "the original header");
check("undo restores the old column name", true);

// Drop with the inline confirmation, then undo and check the data came back too.
await rightClick(`th[data-column="${dropName}"]`);
await waitFor("Boolean(document.querySelector('.column-menu'))", "the header menu (drop)");
await evaluate(`(() => { const b=[...document.querySelectorAll('.column-menu button')].find(x=>/删除这一列…/.test(x.textContent)); b?.click(); return 1; })()`);
const confirmation = await evaluate("document.querySelector('.column-menu')?.innerText ?? ''");
check("dropping asks first, in one inline sentence", /可撤销/.test(confirmation) && /删除/.test(confirmation), confirmation.slice(0, 120));
await evaluate(`(() => { const b=[...document.querySelectorAll('.column-menu button')].find(x=>x.textContent.trim()==='删除这一列'); b?.click(); return 1; })()`);
await waitFor(`!document.querySelector('th[data-column="${dropName}"]')`, "the dropped column");
check("the column disappears", true);

await evaluate(`(() => { const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()==='撤销'); b?.click(); return 1; })()`);
await waitFor(`Boolean(document.querySelector('th[data-column="${dropName}"]'))`, "the restored column");
const restored = await evaluate(`document.querySelector('#cell-r0-c${dropIndex}')?.innerText ?? ''`);
check("undo brings the column back with its data", restored.trim() === beforeDrop.trim(), `${restored} vs ${beforeDrop}`);

ws.close();
const failed = assertions.filter((entry) => !entry.ok);
console.log(`${failed.length === 0 ? "columns-e2e=ok" : "columns-e2e=failed"} ${assertions.length - failed.length}/${assertions.length}`);
if (failed.length > 0) process.exitCode = 1;
