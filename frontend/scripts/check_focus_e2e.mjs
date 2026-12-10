// Headless acceptance for the grid's keyboard focus ring (area GV).
//
// The sheet is one focusable scroll box, but the user's "I am here" is the cursor cell.
// Two indicators (browser outline around the box + ring on the cell) answer a question
// nobody asked; this script holds the sheet to exactly one, and holds Tab to the edge
// rule that keeps the sheet from becoming a keyboard trap.
//
// Prerequisites:
//   node frontend/scripts/check_focus_e2e.mjs
//   CSVX_FOCUS_FRONTEND=http://127.0.0.1:4173/   (serve frontend/dist)
//   CSVX_FOCUS_API=http://127.0.0.1:8809         (a csvx serve with orders.csv)
//   CSVX_FOCUS_CDP=http://127.0.0.1:9333         (chrome --headless --remote-debugging-port)
const FRONTEND = process.env.CSVX_FOCUS_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_FOCUS_API ?? "http://127.0.0.1:8809";
const CDP = process.env.CSVX_FOCUS_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("FOCUS", "orders.csv");

import { fixtureSheet } from "./lib/fixture.mjs";

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
// Page.navigate to the URL the page already has does not reload the document, so state survives between stages: a dialog
// left open by one script hid the grid from the next. Every navigation carries a new ?v=.
let navigateSeq = 0;
function freshUrl(url) {
  navigateSeq += 1;
  return `${url}${url.includes("?") ? "&" : "?"}v=${Date.now()}-${navigateSeq}`;
}
const assertions = [];
function check(label, ok, detail = "") {
  assertions.push({ label, ok: Boolean(ok) });
  console.log(`${ok ? "ok  " : "FAIL"} ${label}${detail ? ` — ${detail}` : ""}`);
}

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
      // chrome is still starting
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
// Chrome modifier bits: Alt=1, Ctrl=2, Meta=4, Shift=8.
async function press(key, { code, vk, modifiers = 0 } = {}) {
  await send("Input.dispatchKeyEvent", {
    type: "keyDown",
    key,
    code: code ?? key,
    windowsVirtualKeyCode: vk ?? 0,
    nativeVirtualKeyCode: vk ?? 0,
    modifiers,
  });
  await send("Input.dispatchKeyEvent", {
    type: "keyUp",
    key,
    code: code ?? key,
    windowsVirtualKeyCode: vk ?? 0,
    nativeVirtualKeyCode: vk ?? 0,
    modifiers,
  });
  await sleep(260);
}

await send("Page.enable");
// A background page receives no focus events: `element.focus()` changes activeElement but React's onFocus never runs, so
// the grid's data-grid-focus stays "none" and the focus script times out — only when this script runs after another stage.
await send("Page.bringToFront");
await send("Runtime.enable");
// The dist rebuild rewrites the same index.html path; a cached copy would silently
// test the previous build.
await send("Network.enable");
await send("Network.setCacheDisabled", { cacheDisabled: true });
await send("Emulation.setDeviceMetricsOverride", {
  width: 1440,
  height: 950,
  deviceScaleFactor: 1,
  mobile: false,
});
await send("Page.navigate", { url: freshUrl(FRONTEND) });
await send("Page.bringToFront");
await sleep(1500);
await evaluate(`(() => {
  for (const key of Object.keys(localStorage)) if (key.startsWith('csvx.')) localStorage.removeItem(key);
  localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)});
  return true;
})()`);
await send("Page.navigate", { url: freshUrl(FRONTEND) });
// The second navigation is the one that matters: without bringing the tab forward, `element.focus()` updates
// activeElement but React's onFocus never runs, so data-grid-focus stays "none" and the wait below times out.
await send("Page.bringToFront");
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
await sleep(1200);
await evaluate(`(() => {
  if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click();
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid tbody tr:not(.spacer)'))", "body rows");

const look = () =>
  evaluate(`(() => {
    const wrap = document.querySelector('.grid-wrap.virtual');
    const cell = document.querySelector('.grid td.cell-selected');
    const wrapStyle = getComputedStyle(wrap);
    const activeCell = wrap.getAttribute('data-active-cell');
    const target = activeCell ? document.getElementById(activeCell) : null;
    return {
      indicator: wrap.getAttribute('data-grid-focus'),
      activeCell,
      // The ring is on the cursor only when the id points at that very cell.
      identifiesCursor: Boolean(target) && target === cell,
      outlineStyle: wrapStyle.outlineStyle,
      outlineWidth: wrapStyle.outlineWidth,
      cellShadow: cell ? getComputedStyle(cell).boxShadow : null,
      focused: document.activeElement === wrap,
      activeElement: document.activeElement ? document.activeElement.className : null,
      activeTag: document.activeElement ? document.activeElement.tagName : null,
      activeInsideGrid: Boolean(document.activeElement) && wrap.contains(document.activeElement),
      nameBox: document.querySelector('.name-box')?.value ?? '',
    };
  })()`);

// 1. Focus with nothing selected: there is nothing to point at, so the box keeps a ring.
await evaluate(`(() => {
  // Blur first: if the grid already had focus (a previous script in the same page), wrap.focus() fires no focus event
  // and the component never learns it owns the keyboard — data-grid-focus stays "none" and this check failed only when
  // the stage ran it after another script.
  if (document.activeElement && document.activeElement.blur) document.activeElement.blur();
  const wrap = document.querySelector('.grid-wrap.virtual');
  wrap.focus();
  return document.activeElement === wrap;
})()`);
await waitFor(
  `document.querySelector('.grid-wrap.virtual')?.getAttribute('data-grid-focus') === 'wrap'`,
  "the grid takes focus (data-grid-focus=wrap)",
);
let state = await look();
console.log(`\nfocus, no cursor: ${JSON.stringify(state)}`);
check("the box takes keyboard focus", state.focused === true, String(state.activeElement));
check(
  "with no cursor the box shows the ring",
  state.indicator === "wrap" && state.outlineStyle === "solid" && parseFloat(state.outlineWidth) >= 2,
  `${state.indicator} / ${state.outlineStyle} ${state.outlineWidth}`,
);
check("with no cursor there is no active cell", state.activeCell === null, String(state.activeCell));

// 2. An arrow key puts the cursor on the first cell: the ring moves onto that cell.
await press("ArrowDown", { code: "ArrowDown", vk: 40 });
state = await look();
console.log(`cursor on first cell: ${JSON.stringify(state)}`);
check("an arrow key selects the first cell", state.indicator === "cell", String(state.indicator));
check(
  "the ring's id names exactly the cursor cell",
  state.identifiesCursor === true && state.activeCell === "cell-r0-c0",
  `${state.activeCell} → ${state.identifiesCursor ? "the cursor" : "another node"}`,
);
check(
  "the box itself draws no second ring",
  state.outlineStyle === "none",
  `${state.outlineStyle} ${state.outlineWidth}`,
);
check(
  "the focused cursor cell gains an outer ring",
  /inset/.test(String(state.cellShadow)) && /0px 0px 0px 1px/.test(String(state.cellShadow)),
  String(state.cellShadow),
);

// 3. Tab inside the sheet still moves the cursor and keeps the focus.
await press("Tab", { code: "Tab", vk: 9 });
state = await look();
console.log(`after Tab: ${JSON.stringify(state)}`);
check(
  "Tab inside the sheet moves the cursor and keeps the focus",
  state.indicator === "cell" && state.activeCell === "cell-r0-c1" && state.focused === true,
  `${state.activeCell} focused=${state.focused}`,
);
check("Tab inside the sheet keeps the id on the cursor", state.identifiesCursor === true, String(state.activeCell));

// 4. Left of the sheet's first cell Tab cannot move, so the browser must take focus out.
await press("Home", { code: "Home", vk: 36 });
await press("ArrowUp", { code: "ArrowUp", vk: 38 });
state = await look();
const atFirst = state.activeCell;
await press("Tab", { code: "Tab", vk: 9, modifiers: 8 }); // Shift+Tab at the first cell
state = await look();
console.log(`Shift+Tab at the first cell (${atFirst}): ${JSON.stringify(state)}`);
check("the first cell was the cursor before escaping", atFirst === "cell-r0-c0", String(atFirst));
check(
  "Shift+Tab at the first cell leaves the sheet",
  state.focused === false && state.indicator === "none",
  `focused=${state.focused} indicator=${state.indicator} active=${state.activeElement}`,
);

// 5. The same at the far edge: Ctrl+End lands on the last cell, Tab leaves again.
await evaluate(`(() => { document.querySelector('.grid-wrap.virtual').focus(); return true; })()`);
await sleep(200);
await press("End", { code: "End", vk: 35, modifiers: 2 });
// Ctrl+End lands on the last row of the *current* column; plain End goes to the last
// column, which is the corner Tab has to escape from.
await press("End", { code: "End", vk: 35 });
state = await look();
const atLast = state.activeCell;
const lastAddress = state.nameBox;
console.log(`Ctrl+End: ${JSON.stringify({ atLast, lastAddress, indicator: state.indicator })}`);
check(
  "Ctrl+End + End put the ring on the last cell",
  state.indicator === "cell" && state.identifiesCursor === true,
  `${atLast} / ${lastAddress}`,
);
await press("Tab", { code: "Tab", vk: 9 });
state = await look();
console.log(`Tab at the last cell: ${JSON.stringify(state)}`);
check(
  "Tab at the last cell hands the focus back to the browser",
  state.focused === false && state.indicator === "none",
  `focused=${state.focused} active=${state.activeElement}`,
);
// A key handed over once is not enough: the whole tab order must be able to walk out,
// or the sheet is still a trap just with more steps.
let presses = 0;
while (presses < 12 && state.activeInsideGrid) {
  await press("Tab", { code: "Tab", vk: 9 });
  state = await look();
  presses += 1;
}
console.log(`tabbed out after ${presses} more press(es): ${JSON.stringify({ active: state.activeElement, inside: state.activeInsideGrid })}`);
check(
  "the tab order walks out of the sheet instead of circling inside it",
  state.activeInsideGrid === false && presses < 12,
  `${presses} press(es), active=${state.activeElement}`,
);

// 6. The editor owns the focus: no ring on the box or the cell while it is open.
await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[2];
  cell.click();
  cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.grid tbody input'))", "cell editor");
state = await look();
console.log(`editor open: ${JSON.stringify(state)}`);
check(
  "an open editor draws no grid focus ring",
  state.indicator === "none" && state.activeCell === null,
  `${state.indicator} / ${state.activeCell}`,
);
check(
  "the editor input is the focused element",
  state.activeTag === "INPUT" && state.activeInsideGrid === true,
  `${state.activeTag} inside=${state.activeInsideGrid}`,
);
await press("Escape", { code: "Escape", vk: 27 });

// 7. Losing focus drops the ring everywhere (a stale ring would lie about focus).
await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[1].children[1];
  cell.click();
  document.querySelector('.grid-wrap.virtual').focus();
  return true;
})()`);
await sleep(300);
state = await look();
const beforeBlur = state.indicator;
await evaluate(`(() => {
  const input = document.querySelector('.formula-bar input');
  if (input) input.focus();
  else document.activeElement?.blur();
  return true;
})()`);
await sleep(300);
state = await look();
console.log(`blur: ${beforeBlur} → ${JSON.stringify(state)}`);
check("the sheet had the ring before the blur", beforeBlur === "cell", String(beforeBlur));
check(
  "losing focus drops the ring and the active cell",
  state.indicator === "none" && state.activeCell === null && state.focused === false,
  `${state.indicator} / ${state.activeCell}`,
);

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
