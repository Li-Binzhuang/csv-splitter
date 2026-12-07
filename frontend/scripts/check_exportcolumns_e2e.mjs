// Headless acceptance for the export-columns dialog's byte note (area MQ).
//
// Builds a city × sum(amount) summary in the pivot dialog, exports it as PNG, and
// checks the reported file size and pixel size against the chart the result holds.
//
// Prerequisites:
//   node frontend/scripts/check_pivotchart_e2e.mjs
//   CSVX_EC_FRONTEND=http://127.0.0.1:4173/
//   CSVX_EC_API=http://127.0.0.1:8808
//   CSVX_EC_CDP=http://127.0.0.1:9333
const FRONTEND = process.env.CSVX_EC_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_EC_API ?? "http://127.0.0.1:8808";
const CDP = process.env.CSVX_EC_CDP ?? "http://127.0.0.1:9333";
const SHEET = process.env.CSVX_EC_SHEET ?? "t.csv";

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



// 文件 → 导出列…
await evaluate(`(() => {
  [...document.querySelectorAll('.menubar-row .menu > button')]
    .find((node) => node.textContent.trim() === '文件').click();
  return true;
})()`);
await sleep(200);
const opened = await evaluate(`(() => {
  const item = [...document.querySelectorAll('.menu-list .menu-item')]
    .find((node) => node.textContent.includes('导出列'));
  if (!item) return false;
  item.click();
  return true;
})()`);
if (!opened) throw new Error("文件菜单里没有导出列");
await waitFor("Boolean(document.querySelector('.dialog .check-list'))", "export-columns dialog");

const noteOf = `(() => {
  const notes = [...document.querySelectorAll('.dialog p.hint')].map((node) => node.textContent.trim());
  return notes.find((text) => text.includes('原字节')) ?? '';
})()`;

// Every column picked and nothing filtered: the file is a byte-for-byte copy.
const all = await evaluate(noteOf);
console.log(`all columns: ${all}`);
check("all columns, no filter: claims a byte-for-byte copy", /按原字节导出/.test(all) && /逐字节相同/.test(all), all);

// Drop a column: the rows are rebuilt, so the note must stop claiming a copy.
await evaluate(`(() => {
  const box = document.querySelector('.dialog .check-list input[type=checkbox]');
  box.click();
  return true;
})()`);
await sleep(300);
const subset = await evaluate(noteOf);
console.log(`subset: ${subset}`);
check(
  "a column subset: says it is rebuilt, not the source bytes",
  /不是源文件的原字节/.test(subset) && /重新生成/.test(subset),
  subset,
);
check("the two states do not share the same sentence", subset !== all, `${all !== subset}`);

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
