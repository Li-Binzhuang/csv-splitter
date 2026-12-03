// Keyboard-only traversal of the floating panel drawer (区 KP).
//
// The drawer floats over the table on a narrow window. Before this, Tab walked out of the
// panel onto the dimmed table's menus: the focus ring sat on controls the user could barely
// see, and there was no way back. This drives the real bundle with real key events and counts
// how many of them land outside, then checks Enter still activates what is focused.
//
//   node frontend/scripts/check_drawerkeys_e2e.mjs
//   CSVX_DRAWERKEYS_API/FRONTEND/CDP/SHEET/ROOT  (same knobs as the other harnesses)
const FRONTEND = process.env.CSVX_DRAWERKEYS_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_DRAWERKEYS_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_DRAWERKEYS_CDP ?? "http://127.0.0.1:9333";

const { preflight } = await import("./lib/preflight.mjs");
await preflight({ name: "check_drawerkeys_e2e", api: API, cdp: CDP, dist: true, apiEnv: "CSVX_DRAWERKEYS_API" });

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function openTarget() {
  for (let attempt = 0; attempt < 40; attempt += 1) {
    try {
      const created = await fetch(`${CDP}/json/new?${encodeURIComponent("about:blank")}`, { method: "PUT" });
      if (created.ok) return await created.json();
    } catch {
      // chrome is still starting
    }
    await sleep(250);
  }
  throw new Error(`cannot open a Chrome target on ${CDP}`);
}

const target = await openTarget();
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  ws.onopen = resolve;
  ws.onerror = reject;
});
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
  const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
  return result.result.value;
}
async function waitFor(expression, label, timeoutMs = 30000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (await evaluate(expression)) return true;
    await sleep(120);
  }
  throw new Error(`timeout waiting for ${label}`);
}

const KEYS = {
  Tab: { code: "Tab", windowsVirtualKeyCode: 9, nativeVirtualKeyCode: 9 },
  Enter: { code: "Enter", windowsVirtualKeyCode: 13, nativeVirtualKeyCode: 13 },
};

/** A real key press: the down event runs the browser's default action, keyUp finishes it.
 *  Enter needs the text-bearing `keyDown`: `rawKeyDown` never reaches a button's activation. */
async function press(key, { shift = false } = {}) {
  const modifiers = shift ? 8 : 0;
  const base = { key, code: KEYS[key].code, windowsVirtualKeyCode: KEYS[key].windowsVirtualKeyCode, nativeVirtualKeyCode: KEYS[key].nativeVirtualKeyCode, modifiers };
  if (key === "Enter") await send("Input.dispatchKeyEvent", { type: "keyDown", ...base, text: "\r", unmodifiedText: "\r" });
  else await send("Input.dispatchKeyEvent", { type: "rawKeyDown", ...base });
  await send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
  await sleep(60);
}

const assertions = [];
function check(name, ok, detail = "") {
  assertions.push({ name, ok });
  console.log(`${ok ? "PASS" : "FAIL"} ${name}${detail ? ` — ${detail}` : ""}`);
}

await send("Page.enable");
await send("Runtime.enable");
await send("Network.enable");
await send("Network.setCacheDisabled", { cacheDisabled: true });

// The page resolves its backend from localStorage and otherwise falls back to 8765, which
// is not the stack this harness was handed. Put the URL it was told about in place first —
// one navigation to the origin is enough to own its storage.
await send("Page.navigate", { url: FRONTEND });
await sleep(600);
const seeded = await evaluate(`(() => {
  try { localStorage.setItem("csvx.apiBase", ${JSON.stringify(API)}); return localStorage.getItem("csvx.apiBase"); }
  catch (problem) { return String(problem); }
})()`);
console.log(`apiBase: ${seeded}`);

async function setViewport(width, height) {
  await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
  await send("Page.navigate", { url: FRONTEND });
  await sleep(1200);
  await waitFor("Boolean(document.querySelector('.grid-wrap.virtual'))", "grid");
  await waitFor("Boolean(document.querySelectorAll('.menubar-row .menu > button').length)", "menubar");
}

/** Opens a panel from 视图 the way a user does: press the menu, press the item. */
async function openPanel(label) {
  await evaluate(`(() => {
    const menus = [...document.querySelectorAll('.menubar-row .menu > button')];
    const view = menus.find((node) => node.textContent.trim() === '视图');
    if (!view) throw new Error('no 视图 menu');
    view.click();
    return true;
  })()`);
  await sleep(200);
  await evaluate(`(() => {
    const items = [...document.querySelectorAll('.menu-list .menu-item')];
    const item = items.find((node) => node.textContent.includes(${JSON.stringify(label)}));
    if (!item) throw new Error('no ${label} item');
    item.click();
    return true;
  })()`);
  await sleep(700);
}

const describe = `(() => {
  const el = document.activeElement;
  if (!el || el === document.body) return { inside: false, label: 'body' };
  const panel = el.closest('.side-drawer');
  return {
    inside: Boolean(panel),
    label: (el.tagName === 'INPUT' ? 'input' : (el.textContent || '').trim().slice(0, 18)) || el.className,
    drawerOpens: Boolean(document.querySelector('.side-drawer')),
  };
})()`;

const focusablesOf = `(() => {
  const panel = document.querySelector('.side-drawer');
  if (!panel) return 0;
  return [...panel.querySelectorAll('button, input, select, textarea, a[href], [tabindex]:not([tabindex="-1"])')]
    .filter((el) => !el.hasAttribute('disabled') && el.offsetParent !== null).length;
})()`;

// ── Narrow window: the drawer floats and must keep the keyboard ────────────────────────
await setViewport(683, 400);
console.log(`\n窄屏 683×400`);
await openPanel("统计面板");

const floating = await evaluate(`(() => {
  const panel = document.querySelector('.side-drawer');
  if (!panel) return { open: false };
  const rect = panel.getBoundingClientRect();
  return {
    open: true,
    position: getComputedStyle(panel).position,
    width: Math.round(rect.width),
    viewport: window.innerWidth,
    focusables: ${focusablesOf},
  };
})()`);
console.log(`抽屉: ${JSON.stringify(floating)}`);
check(
  "the drawer floats over the table at 683px and has controls to walk",
  floating.open && floating.position === "fixed" && floating.focusables >= 3,
  `position=${floating.position} width=${floating.width} focusables=${floating.focusables}`,
);

// Opening the panel must land on the panel's own work, not dismiss it.
const opened = await evaluate(describe);
check(
  "opening the drawer lands on the panel, not on its 关闭 button",
  opened.inside === true && opened.label !== "关闭",
  `focused=${opened.label}`,
);

// Start on the table's own chrome, outside the panel: one Tab must land inside.
await evaluate(`(() => {
  const menus = [...document.querySelectorAll('.menubar-row .menu > button')];
  if (menus[0]) menus[0].focus();
  return true;
})()`);
const beforeTab = await evaluate(describe);
await press("Tab");
const firstTab = await evaluate(describe);
check(
  "the first Tab out of the table lands inside the floating drawer",
  beforeTab.inside === false && firstTab.inside === true,
  `from=${beforeTab.label} to=${firstTab.label}`,
);

// A full lap: press Tab as many times as there are controls, plus a couple extra.
const lap = floating.focusables + 2;
const visited = [];
let escapes = 0;
for (let step = 0; step < lap; step += 1) {
  await press("Tab");
  const now = await evaluate(describe);
  visited.push(now.label);
  if (!now.inside) escapes += 1;
}
// And backwards off the first control.
await evaluate(`(() => {
  const panel = document.querySelector('.side-drawer');
  const items = [...panel.querySelectorAll('button, input, select, textarea, a[href], [tabindex]:not([tabindex="-1"])')]
    .filter((el) => !el.hasAttribute('disabled') && el.offsetParent !== null);
  if (items[0]) items[0].focus();
  return true;
})()`);
await press("Tab", { shift: true });
const wrapped = await evaluate(describe);

console.log(`\n环绕: ${visited.join(" → ")}`);
console.log(`Shift+Tab 从第一项: ${wrapped.label} inside=${wrapped.inside}`);
check(
  `Tabbing ${lap} times out of a ${floating.focusables}-control drawer never lands on the dimmed table`,
  escapes === 0,
  `escapes=${escapes}/${lap}`,
);
check(
  "shift-Tab on the first control wraps to the last one, still inside",
  wrapped.inside === true && visited.includes(wrapped.label),
  `landed on ${wrapped.label}`,
);

// Enter must work on whatever the walk left focused: focus 关闭 and press Enter.
const closed = await evaluate(`(() => {
  const panel = document.querySelector('.side-drawer');
  const button = [...panel.querySelectorAll('button')].find((node) => node.textContent.trim() === '关闭');
  if (!button) return { focused: false };
  button.focus();
  return { focused: document.activeElement === button };
})()`);
await press("Enter");
await sleep(400);
const afterEnter = await evaluate(`(() => ({
  drawer: Boolean(document.querySelector('.side-drawer')),
  focusStayed: Boolean(document.activeElement && document.activeElement.closest('.side-drawer')),
}))()`);
check(
  "Enter activates the focused control: 关闭 closes the drawer",
  closed.focused === true && afterEnter.drawer === false,
  `drawer_open=${afterEnter.drawer}`,
);

// ── Wide window: docked, so the keyboard is not held hostage ──────────────────────────
await setViewport(1280, 800);
console.log(`\n宽屏 1280×800`);
await openPanel("统计面板");
const docked = await evaluate(`(() => {
  const panel = document.querySelector('.side-drawer');
  if (!panel) return { open: false };
  const rect = panel.getBoundingClientRect();
  return { open: true, position: getComputedStyle(panel).position, width: Math.round(rect.width) };
})()`);
const dockedEscape = await (async () => {
  await evaluate(`(() => {
    const panel = document.querySelector('.side-drawer');
    const items = [...panel.querySelectorAll('button, input, select, textarea, a[href], [tabindex]:not([tabindex="-1"])')]
      .filter((el) => !el.hasAttribute('disabled') && el.offsetParent !== null);
    if (items[items.length - 1]) items[items.length - 1].focus();
    return true;
  })()`);
  await press("Tab");
  return evaluate(describe);
})();
console.log(`并排抽屉: ${JSON.stringify(docked)}；Tab 出末项 → ${dockedEscape.label} inside=${dockedEscape.inside}`);
check(
  "a docked drawer does not trap: Tab off its last control leaves the panel",
  docked.open && docked.position !== "fixed" && dockedEscape.inside === false,
  `position=${docked.position} landed=${dockedEscape.label}`,
);

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
