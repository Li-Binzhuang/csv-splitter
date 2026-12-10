// Headless acceptance for table style presets (area EV).
//
// Opens 视图 → 表格样式…, applies presets and checks the grid carries exactly
// the classes each preset declares, that switching drops the previous ones, and
// that the choice survives a reload.
//
// Prerequisites:
//   node frontend/scripts/check_presets_e2e.mjs
//   CSVX_PRESETS_FRONTEND=http://127.0.0.1:4173/
//   CSVX_PRESETS_API=http://127.0.0.1:8765
//   CSVX_PRESETS_CDP=http://127.0.0.1:9333
import { fixtureSheet } from "./lib/fixture.mjs";
import { STYLE_PRESETS, appliedClasses } from "../src/lib/stylepreset.ts";

const FRONTEND = process.env.CSVX_PRESETS_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_PRESETS_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_PRESETS_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("PRESETS", "orders.csv");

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

const openPresets = async () => {
  await evaluate(`(() => {
    [...document.querySelectorAll('.menubar-row .menu > button')]
      .find((node) => node.textContent.trim() === '视图').click();
    return true;
  })()`);
  await sleep(200);
  const clicked = await evaluate(`(() => {
    const item = [...document.querySelectorAll('.menu-list .menu-item')]
      .find((node) => node.textContent.includes('表格样式'));
    if (!item) return false;
    item.click();
    return true;
  })()`);
  if (!clicked) throw new Error("菜单里没有表格样式");
  await waitFor("Boolean(document.querySelector('.preset-dialog'))", "preset dialog");
};

const gridClasses = () =>
  evaluate(`(() => {
    const table = document.querySelector('.grid-wrap.virtual table.grid');
    return table ? table.className.split(/\\s+/).filter((name) => name.startsWith('p-')) : [];
  })()`);

const pick = async (presetId) => {
  await evaluate(`(() => {
    const row = document.querySelector('[data-preset-row="${presetId}"]');
    row.click();
    return true;
  })()`);
  await sleep(300);
};

const closeDialog = async () => {
  await evaluate(`document.querySelector('.preset-dialog .section-head .link-button').click()`);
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

// Open the sheet under test through the gear.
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

const initial = await gridClasses();
check("a fresh sheet starts without preset classes", initial.length === 0, initial.join(",") || "none");

await openPresets();
const rows = await evaluate("document.querySelectorAll('[data-preset-row]').length");
check(
  "the dialog lists every preset",
  rows === STYLE_PRESETS.length,
  `rows=${rows} expected=${STYLE_PRESETS.length}`,
);
check(
  "each row states how many classes it applies",
  await evaluate(`(() => {
    const counts = [...document.querySelectorAll('.preset-count')].map((node) => node.textContent.trim());
    return counts.length === ${STYLE_PRESETS.length} && counts.every((text) => /\\d+ 个样式/.test(text));
  })()`),
  "class counts shown",
);

await pick("report");
const report = await gridClasses();
console.log(`report → ${report.join(",")}`);
check(
  "the report preset puts exactly its three classes on the grid",
  report.length === appliedClasses("report").length &&
    appliedClasses("report").every((name) => report.includes(name)),
  `classes=${report.join(",")}`,
);

await pick("stripes");
const stripes = await gridClasses();
check(
  "switching drops the previous preset's classes",
  stripes.length === appliedClasses("stripes").length && !stripes.includes("p-header"),
  `classes=${stripes.join(",")}`,
);

await closeDialog();
await send("Page.navigate", { url: FRONTEND });
await sleep(1400);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "grid after reload");
await sleep(400);
const restored = await gridClasses();
check(
  "the preset survives a reload",
  restored.length === appliedClasses("stripes").length && restored.includes("p-stripes"),
  `classes=${restored.join(",")}`,
);

await openPresets();
await pick("default");
const cleared = await gridClasses();
check("picking the default removes every preset class", cleared.length === 0, cleared.join(",") || "none");

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
