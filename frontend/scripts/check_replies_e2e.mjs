// Headless acceptance for note replies (area EZ).
//
// Opens a cell note from the right-click menu, adds two replies, checks the list
// and the stored thread agree, deletes one reply, saves the note, and reopens the
// cell to confirm the remaining reply is still there.
//
// Prerequisites:
//   node frontend/scripts/check_replies_e2e.mjs
//   CSVX_REPLIES_FRONTEND=http://127.0.0.1:4173/
//   CSVX_REPLIES_API=http://127.0.0.1:8765
//   CSVX_REPLIES_CDP=http://127.0.0.1:9333
const FRONTEND = process.env.CSVX_REPLIES_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_REPLIES_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_REPLIES_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("REPLIES", "orders.csv");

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

const openNote = async () => {
  await evaluate(`(() => {
    const cell =
      document.querySelector('.grid tbody tr:not(.spacer) td:nth-child(3)') ??
      document.querySelectorAll('.grid tbody tr td')[3];
    const rect = cell.getBoundingClientRect();
    cell.dispatchEvent(new MouseEvent('contextmenu', {
      bubbles: true,
      clientX: rect.left + 10,
      clientY: rect.top + 5,
    }));
    return true;
  })()`);
  await waitFor("Boolean(document.querySelector('.context-menu'))", "cell context menu");
  await sleep(150);
  const clicked = await evaluate(`(() => {
    const item = [...document.querySelectorAll('.context-menu button')]
      .find((node) => node.textContent.includes('备注'));
    if (!item) return false;
    item.click();
    return true;
  })()`);
  if (!clicked) throw new Error("右键菜单里没有备注");
  await waitFor("Boolean(document.querySelector('.comment-thread-dialog'))", "note dialog");
};

const addReply = async (text) => {
  await evaluate(`(() => {
    const input = document.querySelector('.reply-compose input');
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    setter.call(input, ${JSON.stringify(text)});
    input.dispatchEvent(new Event('input', { bubbles: true }));
    return true;
  })()`);
  await sleep(120);
  await evaluate(`(() => {
    document.querySelector('.reply-compose button').click();
    return true;
  })()`);
  await sleep(250);
};

const storedReplies = () =>
  evaluate(`(() => {
    const raw = localStorage.getItem('csvx.replies.v1');
    if (!raw) return 0;
    const parsed = JSON.parse(raw);
    const sheet = parsed[${JSON.stringify(SHEET)}];
    if (!sheet) return 0;
    const address = Object.keys(sheet)[0];
    return Array.isArray(sheet[address]) ? sheet[address].length : 0;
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

await openNote();
check(
  "a fresh cell starts with no replies",
  (await evaluate("document.querySelectorAll('[data-reply-item]').length")) === 0,
  "0 replies",
);

await addReply("第一次复核：口径按季度");
await addReply("第二次复核：和财务对齐");
const shown = await evaluate("document.querySelectorAll('[data-reply-item]').length");
const stored = await storedReplies();
const head = await evaluate(`document.querySelector('.reply-head')?.textContent?.trim() ?? ''`);
console.log(`shown=${shown} stored=${stored} head=${head}`);
check("the reply list shows every saved reply", shown === 2 && stored === 2, `shown=${shown} stored=${stored}`);
check("the thread header counts the replies in words", /2 条回复/.test(head), head);

// Delete the first reply.
await evaluate(`(() => {
  const item = document.querySelector('[data-reply-item="0"]');
  [...item.querySelectorAll('button')].at(-1).click();
  return true;
})()`);
await sleep(300);
const afterDelete = await evaluate("document.querySelectorAll('[data-reply-item]').length");
const storedAfterDelete = await storedReplies();
check(
  "deleting a reply removes exactly one",
  afterDelete === 1 && storedAfterDelete === 1,
  `shown=${afterDelete} stored=${storedAfterDelete}`,
);

// Save the note, close, reopen: the remaining reply is still in the thread.
await evaluate(`(() => {
  [...document.querySelectorAll('.comment-thread-dialog .dialog-actions button')][0].click();
  return true;
})()`);
await sleep(400);
await openNote();
const reopened = await evaluate("document.querySelectorAll('[data-reply-item]').length");
const reopenedText = await evaluate(
  `document.querySelector('[data-reply-item="0"] .reply-text')?.textContent?.trim() ?? ''`,
);
check(
  "reopening the cell shows the remaining reply",
  reopened === 1 && /财务/.test(reopenedText),
  `${reopened} reply: ${reopenedText}`,
);

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
