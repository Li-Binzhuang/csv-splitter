// Headless acceptance for the snapshot comparison (area AN).
//
// Saves snapshot A on the unfiltered sheet, applies a column filter through the
// visible dialog, saves snapshot B, then checks the dialog's difference against
// the same two pages fetched independently from the API: the difference must be
// the symmetric difference of the two row sets (|A △ B| = onlyA + onlyB).
//
// Prerequisites:
//   node frontend/scripts/check_snapshots_e2e.mjs
//   CSVX_SNAP_FRONTEND=http://127.0.0.1:4173/   (serve frontend/dist)
//   CSVX_SNAP_API=http://127.0.0.1:8765         (a running csvx serve)
//   CSVX_SNAP_CDP=http://127.0.0.1:9333         (chrome --headless --remote-debugging-port)
const FRONTEND = process.env.CSVX_SNAP_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_SNAP_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_SNAP_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("SNAP", "orders.csv");
const FILTER_COLUMN = process.env.CSVX_SNAP_COLUMN ?? "city";
const FILTER_VALUE = process.env.CSVX_SNAP_VALUE ?? "Puebla";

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

const openDialog = async () => {
  await evaluate(`(() => {
    const menus = [...document.querySelectorAll('.menubar-row .menu > button')];
    menus.find((node) => node.textContent.trim() === '数据').click();
    return true;
  })()`);
  await sleep(200);
  await evaluate(`(() => {
    const items = [...document.querySelectorAll('.menu-list .menu-item')];
    const item = items.find((node) => node.textContent.includes('快照对比'));
    if (!item) return false;
    item.click();
    return true;
  })()`);
  await waitFor("Boolean(document.querySelector('.snapshot-dialog'))", "snapshot dialog");
};

const saveSnapshot = async (index) => {
  await evaluate(`(() => {
    const row = document.querySelectorAll('.snapshot-table tbody tr')[${index}];
    row.querySelector('button').click();
    return true;
  })()`);
  await waitFor(
    "Boolean(document.querySelector('.snapshot-dialog .notice'))",
    `snapshot ${index} saved`,
  );
  return evaluate(`document.querySelector('.snapshot-dialog .notice').textContent.trim()`);
};

const fingerprint = (cells) => cells.join("\u0001");
const fetchRows = async (where) => {
  const params = new URLSearchParams({ path: SHEET, start: "0", count: "1000" });
  if (where) params.set("where", where);
  const response = await fetch(`${API}/rows?${params}`);
  if (!response.ok) throw new Error(`/rows ${response.status}`);
  const body = await response.json();
  return body.rows.map(fingerprint);
};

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
  // A stale view would restore a filter and make A a filtered sample.
  for (const key of Object.keys(localStorage)) {
    if (key.startsWith('csvx.')) localStorage.removeItem(key);
  }
  localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)});
  return true;
})()`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1200);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual'))", "grid");

// Open the sheet under test through the settings gear.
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
await sleep(800);
await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
await waitFor(`document.querySelector('.work-tab.active [role="tab"]')?.textContent.trim() === ${JSON.stringify(SHEET)}`, "sheet tab");

// A = the unfiltered page.
await openDialog();
const noticeA = await saveSnapshot(0);
console.log(`A: ${noticeA}`);
await evaluate(`document.querySelector('.snapshot-dialog .section-head .link-button').click()`);
await sleep(300);

// Apply a filter through the visible filter builder, then B = the filtered page.
await evaluate(`(() => {
  const quick = [...document.querySelectorAll('.quick-tools button.quick-tool')];
  quick.find((node) => node.textContent.trim() === '筛选').click();
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.dialog-backdrop'))", "filter dialog");
await evaluate(`(() => {
  const dialog = document.querySelector('.dialog-backdrop');
  const columnSelect = dialog.querySelectorAll('select')[0];
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  const option = [...columnSelect.options].find((entry) => entry.value === ${JSON.stringify(FILTER_COLUMN)});
  setter.call(columnSelect, option.value);
  columnSelect.dispatchEvent(new Event('change', { bubbles: true }));
  return option.value;
})()`);
await sleep(250);
await evaluate(`(() => {
  const dialog = document.querySelector('.dialog-backdrop');
  const input = dialog.querySelector('input');
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  setter.call(input, ${JSON.stringify(FILTER_VALUE)});
  input.dispatchEvent(new Event('input', { bubbles: true }));
  return true;
})()`);
await sleep(200);
await evaluate(`(() => {
  const dialog = document.querySelector('.dialog-backdrop');
  [...dialog.querySelectorAll('button')].find((node) => node.textContent.trim() === 'add filter').click();
  return true;
})()`);
await sleep(1200);
const pill = await evaluate(`document.querySelector('.query-pill')?.textContent.trim() ?? ''`);
console.log(`filter applied: ${pill}`);
check("the filter is described in words, not syntax", pill.length > 0 && !/where:|city=/.test(pill), pill);

await openDialog();
const noticeB = await saveSnapshot(1);
console.log(`B: ${noticeB}`);
await sleep(400);

const shown = await evaluate(`(() => {
  const summary = document.querySelector('.snapshot-summary')?.textContent?.trim() ?? '';
  const hint = document.querySelector('.snapshot-dialog .hint:last-of-type')?.textContent?.trim() ?? '';
  const rows = [...document.querySelectorAll('.snapshot-rows tbody tr')].map((tr) => tr.textContent.trim());
  const digits = summary.match(/仅 A (\\d+)/);
  const digitsB = summary.match(/仅 B (\\d+)/);
  const total = summary.match(/差异 (\\d+)/);
  return {
    summary,
    hint,
    onlyA: digits ? Number(digits[1]) : null,
    onlyB: digitsB ? Number(digitsB[1]) : null,
    symmetric: total ? Number(total[1]) : null,
    listedRows: rows.length,
  };
})()`);
console.log(`dialog: ${JSON.stringify(shown)}`);

const pageA = await fetchRows("");
const pageB = await fetchRows(`${FILTER_COLUMN}=${FILTER_VALUE}`);
const countA = new Map();
for (const row of pageA) countA.set(row, (countA.get(row) ?? 0) + 1);
const countB = new Map();
for (const row of pageB) countB.set(row, (countB.get(row) ?? 0) + 1);
let expectedOnlyA = 0;
let expectedOnlyB = 0;
for (const [row, count] of countA) expectedOnlyA += Math.max(0, count - (countB.get(row) ?? 0));
for (const [row, count] of countB) expectedOnlyB += Math.max(0, count - (countA.get(row) ?? 0));
const expectedSymmetric = expectedOnlyA + expectedOnlyB;
console.log(
  `api: A=${pageA.length} B=${pageB.length} onlyA=${expectedOnlyA} onlyB=${expectedOnlyB} symmetric=${expectedSymmetric}`,
);

check(
  "the dialog's difference equals the symmetric difference",
  shown.symmetric === expectedSymmetric,
  `dialog=${shown.symmetric} api=${expectedSymmetric}`,
);
check(
  "only A and only B add up to the displayed difference",
  shown.onlyA === expectedOnlyA &&
    shown.onlyB === expectedOnlyB &&
    shown.symmetric === shown.onlyA + shown.onlyB,
  `A=${shown.onlyA}/${expectedOnlyA} B=${shown.onlyB}/${expectedOnlyB}`,
);
const coverage = await evaluate(`(() => {
  const notes = [...document.querySelectorAll('.snapshot-dialog p')].map((node) => node.textContent.trim());
  return notes.find((text) => text.includes('全量结果') || text.includes('样本成立')) ?? '';
})()`);
console.log(`coverage note: ${coverage}`);
check(
  "the dialog says whether the difference is the full result or a sample",
  /全量结果|样本成立/.test(coverage),
  coverage.slice(0, 60),
);
check(
  "the rows are listed, capped at 30",
  shown.listedRows > 0 && shown.listedRows === Math.min(30, expectedSymmetric),
  `${shown.listedRows} row(s)`,
);

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
