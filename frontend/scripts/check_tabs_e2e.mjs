// Headless acceptance for the workbook tab strip (area AR).
//
// Drives the *built* frontend in real Chrome over the DevTools protocol: opens
// every file the served root lists through the visible file dropdown, then checks
// that the strip has one tab per open file, that clicking a tab switches the grid,
// that closing hands over a neighbour, and that a reload restores the strip.
//
// Prerequisites (not part of `npm test` — it needs Chrome and a live serve):
//   node frontend/scripts/check_tabs_e2e.mjs            # uses the defaults below
//
//   CSVX_TABS_FRONTEND=http://127.0.0.1:4173/   # `npm run build` then serve dist/
//   CSVX_TABS_API=http://127.0.0.1:8765         # a running `csvx serve`
//   CSVX_TABS_CDP=http://127.0.0.1:9333         # chrome --headless --remote-debugging-port
//
// The served root must list at least two files for the switching checks; with one
// file the script reports the tab count and skips the rest.
const FRONTEND = process.env.CSVX_TABS_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_TABS_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_TABS_CDP ?? "http://127.0.0.1:9333";

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
// Page.navigate to the URL the page already has does not reload the document, so state survives between stages: a dialog
// left open by one script hid the grid from the next. Every navigation carries a new ?v=.
let navigateSeq = 0;
function freshUrl(url) {
  navigateSeq += 1;
  return `${url}${url.includes("?") ? "&" : "?"}v=${Date.now()}-${navigateSeq}`;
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

const state = () =>
  evaluate(`(() => {
    const tabs = [...document.querySelectorAll('[data-work-tab]')];
    const active = document.querySelector('.work-tab.active [role="tab"]');
    return {
      tabs: tabs.length,
      labels: tabs.map((node) => node.querySelector('[role="tab"]').textContent.trim()),
      active: active ? active.textContent.trim() : null,
      selectedCount: document.querySelectorAll('[role="tab"][aria-selected="true"]').length,
      roleTablist: Boolean(document.querySelector('[role="tablist"][aria-label="打开的文件"]')),
      headers: [...document.querySelectorAll('.grid thead th .funnel')]
        .map((node) => (node.getAttribute('aria-label') || '').replace('筛选 ', ''))
        .filter((text) => text.length > 0),
      landing: Boolean(document.querySelector('.empty-landing')),
      landingText: document.querySelector('.empty-landing .hint')?.textContent?.trim() ?? null,
    };
  })()`);

// Files open from the settings gear (the top bar only keeps menus and tools).
const openViaDropdown = async (path) => {
  await evaluate(`(() => {
    if (!document.querySelector('.settings-panel')) document.querySelector('.settings-button').click();
    return true;
  })()`);
  await sleep(250);
  const opened = await evaluate(`(() => {
    const rows = [...document.querySelectorAll('.settings-panel .settings-row')];
    const row = rows.find((node) => node.textContent.includes('打开表格'));
    if (!row) return null;
    const select = row.querySelector('select');
    const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
    setter.call(select, ${JSON.stringify(path)});
    select.dispatchEvent(new Event('change', { bubbles: true }));
    return select.value;
  })()`);
  await sleep(200);
  await evaluate(`(() => {
    const panel = document.querySelector('.settings-panel');
    if (panel) document.querySelector('.settings-button').click();
    return true;
  })()`);
  await sleep(150);
  return opened;
};

const clickTab = (index) =>
  evaluate(`(() => {
    document.querySelectorAll('[data-work-tab] [role="tab"]')[${index}].click();
    return true;
  })()`);

const closeActiveTab = () =>
  evaluate(`(() => {
    document.querySelector('.work-tab.active .work-tab-close').click();
    return true;
  })()`);

const schemaColumns = async (path) => {
  const schema = await (await fetch(`${API}/schema?path=${encodeURIComponent(path)}`)).json();
  return schema.columns.map((column) => column.name);
};

const assertions = [];
const check = (name, ok, detail) => {
  assertions.push({ name, ok });
  console.log(`${ok ? "PASS" : "FAIL"} ${name}${detail ? ` — ${detail}` : ""}`);
};

await send("Page.enable");
// A background page receives no focus events: `element.focus()` changes activeElement but React's onFocus never runs, so
// the grid's data-grid-focus stays "none" and the focus script times out — only when this script runs after another stage.
await send("Page.bringToFront");
await send("Runtime.enable");
await send("Page.navigate", { url: freshUrl(FRONTEND) });
await waitFor("Boolean(document.querySelector('.settings-button'))", "app shell", 15000);
await evaluate(`(() => {
  localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)});
  localStorage.removeItem('csvx.worktabs.v1');
  localStorage.removeItem('csvx.recent.v1');
  return true;
})()`);
await send("Page.navigate", { url: freshUrl(FRONTEND) });
await waitFor("document.querySelectorAll('[data-work-tab]').length >= 1", "the first tab");

const first = await state();
const files = (await (await fetch(`${API}/files?dir=.`)).json()).files.map((file) => file.path);
const toOpen = files.filter((path) => path !== first.active);
for (const [index, path] of toOpen.entries()) {
  await openViaDropdown(path);
  await waitFor(
    `document.querySelectorAll('[data-work-tab]').length === ${2 + index}`,
    `tab ${2 + index}`,
  );
}

const newest = toOpen.at(-1) ?? first.active;
const three = await state();
const newestColumns = await schemaColumns(newest);
console.log("after opening every listed file:", JSON.stringify(three));
console.log("files listed by serve:", JSON.stringify(files));

check(
  "tab count equals the number of open files",
  three.tabs === files.length && three.tabs === 1 + toOpen.length,
  `tabs=${three.tabs} files=${files.length}`,
);
check("one aria-selected tab", three.selectedCount === 1, `selected=${three.selectedCount}`);
check("tablist role announced", three.roleTablist, "role=tablist aria-label=打开的文件");
check(
  "the newest file becomes the active tab",
  // The label carries the unsaved-edits marker (「orders.csv · 已改 1」) when the sheet has history, so the tab is
  // identified by its path, not by the whole label.
  typeof three.active === "string" && three.active.split(" · ")[0] === newest,
  `active=${three.active} expected=${newest}`,
);
check(
  "the grid follows the active tab",
  newestColumns.every((column) => three.headers.includes(column)),
  `headers=${three.headers.join(",")}`,
);

if (toOpen.length === 0) {
  console.log("only one file is listed: switching checks skipped");
} else {
  await clickTab(0);
  await sleep(800);
  const switched = await state();
  const firstColumns = await schemaColumns(first.active);
  check(
    "clicking a tab switches the sheet",
    switched.active === first.active &&
      firstColumns.every((column) => switched.headers.includes(column)),
    `active=${switched.active} headers=${switched.headers.join(",")}`,
  );

  await closeActiveTab();
  await sleep(600);
  const afterClose = await state();
  check(
    "closing the active tab removes it and hands over a neighbour",
    afterClose.tabs === three.tabs - 1 &&
      afterClose.selectedCount === 1 &&
      !afterClose.labels.includes(first.active),
    `tabs=${afterClose.tabs} active=${afterClose.active}`,
  );

  await send("Page.navigate", { url: freshUrl(FRONTEND) });
  await sleep(1800);
  await waitFor("document.querySelectorAll('[data-work-tab]').length >= 1", "restored tabs");
  const restored = await state();
  check(
    "tabs survive a reload",
    restored.tabs === afterClose.tabs &&
      restored.labels.join(",") === afterClose.labels.join(","),
    `labels=${restored.labels.join(",")}`,
  );

  // One click at a time, like a person: each click re-renders the strip.
  for (let index = restored.tabs; index > 0; index -= 1) {
    await closeActiveTab();
    await sleep(300);
  }
  const empty = await state();
  check(
    "closing every tab shows the landing view instead of reopening a file",
    empty.tabs === 0 && empty.landing && /标签已全部关闭/.test(empty.landingText ?? ""),
    `tabs=${empty.tabs} text=${empty.landingText}`,
  );
}

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
