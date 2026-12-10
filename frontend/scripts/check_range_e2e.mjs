// Headless acceptance for numeric range filtering (area FC).
//
// Opens 数据 → 数值区间筛选…, picks a numeric column, sets both bounds, applies,
// and checks that the generated condition carries exactly those bounds and that
// the backend matches the same rows for it.
//
// Prerequisites:
//   node frontend/scripts/check_range_e2e.mjs
//   CSVX_RANGE_FRONTEND=http://127.0.0.1:4173/
//   CSVX_RANGE_API=http://127.0.0.1:8765
//   CSVX_RANGE_CDP=http://127.0.0.1:9333
const FRONTEND = process.env.CSVX_RANGE_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_RANGE_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_RANGE_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("RANGE", "orders.csv");
const COLUMN = process.env.CSVX_RANGE_COLUMN ?? "amount";
// The bounds come from the dialog's own range, not from constants: the column's min/max clamp the inputs, so a sheet whose
// values run 10–30 silently turned 1000/5000 into 30/30 and the condition read 「不小于 30」. Deriving them makes the script
// work on any fixture.
let LO = 1000;
let HI = 5000;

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

const openRange = async () => {
  await evaluate(`(() => {
    [...document.querySelectorAll('.menubar-row .menu > button')]
      .find((node) => node.textContent.trim() === '数据').click();
    return true;
  })()`);
  await sleep(200);
  const clicked = await evaluate(`(() => {
    const item = [...document.querySelectorAll('.menu-list .menu-item')]
      .find((node) => node.textContent.includes('数值区间筛选'));
    if (!item) return false;
    item.click();
    return true;
  })()`);
  if (!clicked) throw new Error("菜单里没有数值区间筛选");
  await waitFor("Boolean(document.querySelector('.range-dialog'))", "range dialog");
};

const pickColumn = async (column) => {
  await evaluate(`(() => {
    const select = document.querySelector('.range-dialog select');
    const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
    setter.call(select, ${JSON.stringify(column)});
    select.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  })()`);
  await waitFor(
    "document.querySelectorAll('.range-dialog input[type=number]').length === 2",
    "range bounds loaded",
    20000,
  );
  await sleep(300);
};

const setBound = async (index, value) => {
  await evaluate(`(() => {
    const input = document.querySelectorAll('.range-dialog input[type=number]')[${index}];
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    setter.call(input, ${JSON.stringify(String(value))});
    input.dispatchEvent(new Event('input', { bubbles: true }));
    return true;
  })()`);
  await sleep(250);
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
await sleep(500);

await openRange();
const options = await evaluate(
  `[...document.querySelectorAll('.range-dialog select option')].map((node) => node.value)`,
);
console.log(`numeric columns: ${options.join(", ")}`);
check("the dialog offers the numeric columns", options.includes(COLUMN), options.join(","));

await pickColumn(COLUMN);
const boundsText = await evaluate(
  `[...document.querySelectorAll('.range-dialog p.hint')].map((n) => n.textContent.trim()).join(" | ")`,
);
console.log(`bounds: ${boundsText}`);
check("the dialog reads the column's real range", /范围/.test(boundsText), boundsText.slice(0, 60));

const span = await evaluate(`(() => {
  const slider = document.querySelector('.range-dialog input[type=range]');
  if (!slider) return null;
  return { min: Number(slider.min), max: Number(slider.max) };
})()`);
if (span && Number.isFinite(span.min) && Number.isFinite(span.max) && span.max > span.min) {
  // A quarter and three quarters of the real range: inside it, so nothing clamps, and still two distinct bounds.
  LO = Math.round(span.min + (span.max - span.min) * 0.25);
  HI = Math.round(span.min + (span.max - span.min) * 0.75);
}
await setBound(0, LO);
await setBound(1, HI);
await sleep(300);
const description = await evaluate(
  `[...document.querySelectorAll('.range-dialog p.hint')].at(-1)?.textContent?.trim() ?? ''`,
);
console.log(`condition: ${description}`);
check(
  "the condition names both bounds in words",
  description.includes(String(LO)) && description.includes(String(HI)),
  description,
);

await evaluate(`(() => {
  [...document.querySelectorAll('.range-dialog .dialog-actions button')]
    .find((node) => node.textContent.includes('应用区间')).click();
  return true;
})()`);
await sleep(1500);

// The filtered count lands after the first filtered page; wait for it.
await waitFor(
  // The footer says 「已筛选 N 行」; the English "filtered N" it used to match was translated away.
  `/已筛选 [\\d,]+ 行|筛选后 [\\d,]+ 行/.test(document.querySelector('.table-footer')?.textContent ?? '')`,
  "filtered row count in the status bar（已筛选 N 行）",
  25000,
);
await sleep(500);
const state = await evaluate(`(() => {
  const notice = document.querySelector('.notice')?.textContent?.trim() ?? '';
  const status = document.querySelector('.table-footer')?.textContent?.trim() ?? '';
  return { notice, status };
})()`);
console.log(`notice: ${state.notice}`);
check(
  "applying reports the range in words",
  /from|介于/.test(state.notice) && state.notice.includes(String(LO)),
  state.notice || "no notice",
);
check("the status bar shows a filter is active", /筛选已生效/.test(state.status), state.status.slice(0, 60));

// Independent truth: count the rows inside the bounds with SQL, not with the
// same endpoint the grid used.
const sql = `SELECT COUNT(*) AS n FROM t WHERE "${COLUMN}" >= ${LO} AND "${COLUMN}" <= ${HI}`;
const truth = await (
  await fetch(`${API}/query?path=${encodeURIComponent(SHEET)}&sql=${encodeURIComponent(sql)}&limit=1`)
).json();
const expected = Number(truth.rows[0][0]);
const filtered = await (await fetch(`${API}/filter?path=${encodeURIComponent(SHEET)}&where=${encodeURIComponent(`${COLUMN}>=${LO}|${COLUMN}<=${HI}`)}&limit=1`)).json();
// The footer reads 「已筛选 N 行」; matching the old English "filtered N" produced -1 on every run.
const shown = Number(
  (state.status.match(/(?:已筛选|筛选后)\s*([\d,]+)\s*行/) ?? [])[1]?.replace(/,/g, "") ?? "-1",
);
console.log(`sql truth=${expected} filter=${filtered.matched} status rows=${shown}`);
check(
  "the grid's row count equals the true count inside the bounds",
  shown === expected && expected > 0,
  `${shown} vs sql ${expected}`,
);
check(
  "a joined clause is counted as AND by /filter",
  Number(filtered.matched) === expected,
  `filter=${filtered.matched} sql=${expected}`,
);

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
