// Headless acceptance for editing inside a filtered view (area FL).
//
// With a filter on, a page row is not a file row. `/rows?rowIds=1` returns the real
// 0-based file rows, the grid shows those numbers and edits the row the user sees.
//
// Prerequisites:
//   node frontend/scripts/check_filteredit_e2e.mjs
//   CSVX_FE_FRONTEND=http://127.0.0.1:4173/
//   CSVX_FE_API=http://127.0.0.1:8808      (a writable copy of a small sheet)
//   CSVX_FE_CDP=http://127.0.0.1:9333
const FRONTEND = process.env.CSVX_FE_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_FE_API ?? "http://127.0.0.1:8808";
const CDP = process.env.CSVX_FE_CDP ?? "http://127.0.0.1:9333";
const BASE_SHEET = process.env.CSVX_FE_SHEET ?? "t.csv";
// Each run copies the base sheet under a new name: the edit is a compare-and-set,
// so a reused file would fail on the value a previous run already wrote.
const SHEET = `${BASE_SHEET.replace(/\.csv$/, "")}-${Date.now()}.csv`;

const fs = await import("node:fs/promises");
const root = process.env.CSVX_FE_ROOT ?? "/tmp/csvx-fl";

const { preflight } = await import("./lib/preflight.mjs");
await preflight({ name: "check_filteredit_e2e", api: API, cdp: CDP, root, sheet: BASE_SHEET, dist: true, apiEnv: "CSVX_FE_API" });
await fs.copyFile(`${root}/${BASE_SHEET}`, `${root}/${SHEET}`);
await fs.rm(`${root}/${SHEET}.journal`, { force: true });
const CLAUSE = "city=CDMX";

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
    await sleep(120);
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
// Without this the browser serves the previous build's CSS from cache and every
// style assertion silently tests the old code.
await send("Network.enable");
await send("Network.setCacheDisabled", { cacheDisabled: true });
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

// Open the sheet and apply the filter through the filter dialog's clause field.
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
await sleep(400);

// Apply the filter the way the app remembers it: seed the per-sheet view, reopen.
await evaluate(`(() => {
  localStorage.setItem('csvx.view.v1', JSON.stringify({ ${JSON.stringify(SHEET)}: { where: ${JSON.stringify(CLAUSE)}, order: '' } }));
  return true;
})()`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1800);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "filtered grid");
await waitFor(
  `(document.querySelector('.table-footer')?.textContent ?? '').includes('filtered')`,
  "filtered count",
  30000,
);

// The sheet may still be read-only; unlock when the grid says so.
const lockedNow = await evaluate(`document.querySelector('.grid-wrap')?.dataset.locked`);
if (lockedNow === "true") {
  await evaluate(`(() => {
    [...document.querySelectorAll('.menubar-row .menu > button')]
      .find((node) => node.textContent.trim() === '编辑').click();
    return true;
  })()`);
  await sleep(200);
  await evaluate(`(() => {
    [...document.querySelectorAll('.menu-list .menu-item')]
      .find((node) => node.textContent.includes('锁定 / 解锁编辑')).click();
    return true;
  })()`);
  await sleep(500);
}

// Ask the API what the page really is, then check the grid agrees.
const ids = await (
  await fetch(`${API}/rows?path=${encodeURIComponent(SHEET)}&where=${encodeURIComponent(CLAUSE)}&start=0&count=3&rowIds=1`)
).json();
const expectedIds = ids.rowIds ?? [];
console.log(`api rowIds=${JSON.stringify(expectedIds)} rows=${JSON.stringify(ids.rows.map((row) => row[0]))}`);
check("the server reports file rows for a filtered page", expectedIds.length === ids.rows.length && expectedIds.length > 0, `${expectedIds.length} ids`);

const shownNumbers = await evaluate(
  `[...document.querySelectorAll('.grid tbody tr td.row-number')].slice(0, 3).map((td) => Number(td.textContent.trim()))`,
);
console.log(`grid row numbers=${JSON.stringify(shownNumbers)} expected=${JSON.stringify(expectedIds.map((n) => n + 1))}`);
check(
  "the grid shows the file row numbers, not the page position",
  JSON.stringify(shownNumbers) === JSON.stringify(expectedIds.map((n) => n + 1)),
  JSON.stringify(shownNumbers),
);

// Edit the first visible row and confirm the write lands on that file row.
const journalBefore = await (await fetch(`${API}/journal?path=${encodeURIComponent(SHEET)}`)).json();
await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[2];
  cell.click();
  cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.grid tbody input'))", "cell editor", 15000);
await evaluate(`(() => {
  const input = document.querySelector('.grid tbody input');
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  setter.call(input, 'Zz-filtered');
  input.dispatchEvent(new Event('input', { bubbles: true }));
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.preview-actions button'))", "edit preview", 20000);
const applyDisabled = await evaluate(
  `[...document.querySelectorAll('.preview-actions button')].find((b) => b.textContent.trim() === 'apply')?.disabled`,
);
await evaluate(`(() => {
  const button = [...document.querySelectorAll('.preview-actions button')]
    .find((node) => node.textContent.trim() === 'apply');
  if (button && !button.disabled) button.click();
  return true;
})()`);
await sleep(1500);
const journalAfter = await (await fetch(`${API}/journal?path=${encodeURIComponent(SHEET)}`)).json();
const notice = await evaluate(`document.querySelector('.workbench > .notice')?.textContent?.trim() ?? ''`);
const firstOp = journalAfter.operations?.[0]?.description ?? "";
console.log(`apply disabled=${applyDisabled} · journal ${journalBefore.count}→${journalAfter.count} · op="${firstOp}" · notice="${notice}"`);

check("the staged edit passes validation", applyDisabled === false, String(applyDisabled));
check("the write lands in the journal", Number(journalAfter.count) === Number(journalBefore.count) + 1, `${journalBefore.count}→${journalAfter.count}`);
check(
  "the write targets the row the user saw",
  firstOp.includes(`row ${expectedIds[0] + 1} `) || firstOp.includes(`row ${expectedIds[0] + 1}'`),
  firstOp,
);

// The export command must write the edited value. The edit moved the cell out of the
// active filter, so this runs with the view cleared — the file must match the grid.
await evaluate(`localStorage.setItem('csvx.view.v1', JSON.stringify({ ${JSON.stringify(SHEET)}: { where: '', order: '' } }))`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1800);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "unfiltered grid");
// The command opens the download in a later tick, so the override must be installed
// before the click and read after it — restoring it inline would swallow the URL.
await evaluate(`(() => {
  window.__csvxExportSeen = [];
  const opener = window.open;
  window.open = function (url) { window.__csvxExportSeen.push(String(url ?? "")); return null; };
  window.__csvxExportRestore = () => { window.open = opener; };
  const button = [...document.querySelectorAll('.menubar-row .menu > button')]
    .find((node) => node.textContent.trim() === '文件');
  button.click();
  return true;
})()`);
await sleep(300);
await evaluate(`(() => {
  const item = [...document.querySelectorAll('.menu-list .menu-item')]
    .find((node) => node.textContent.trim().startsWith('导出 CSV'));
  if (item) item.click();
  return true;
})()`);
await sleep(800);
const exportUrl = await evaluate("window.__csvxExportSeen[0] ?? null");
await evaluate("window.__csvxExportRestore?.()");
let exported = "";
if (exportUrl) {
  exported = await (await fetch(exportUrl)).text();
}
console.log(`export url=${String(exportUrl).slice(0, 120)} bytes=${exported.length}`);
check(
  "the export link asks for the edited sheet",
  String(exportUrl).includes("apply-edits=1"),
  String(exportUrl).slice(0, 90),
);
check(
  "the exported file contains the edit",
  exported.includes("Zz-filtered"),
  exported ? "file has the edited value" : "no export captured",
);

// The page keeps a short record of what just happened; the export above must be in it.
const activity = await evaluate("localStorage.getItem('csvx.activity.v1') ?? ''");
let recorded = [];
try {
  recorded = JSON.parse(activity || "[]");
} catch {
  recorded = [];
}
const exportLines = recorded.filter((entry) => entry?.kind === "export");
console.log(`activity entries=${recorded.length} exports=${exportLines.length} first="${exportLines[0]?.detail ?? ""}"`);
check(
  "the export leaves a line in the activity log",
  exportLines.length > 0 && /导出 CSV/.test(exportLines[0].detail),
  exportLines[0]?.detail ?? "no entry",
);
check(
  "the log also remembers the edit",
  recorded.some((entry) => entry?.kind === "edit"),
  recorded.map((entry) => entry?.kind).join(","),
);

// Sorting by clicking a column header must leave its own line.
await evaluate(`(() => {
  const header = [...document.querySelectorAll('.grid thead th')]
    .find((node) => node.textContent.trim().startsWith('amount'));
  if (header) header.click();
  return true;
})()`);
await sleep(800);
const afterSort = JSON.parse((await evaluate("localStorage.getItem('csvx.activity.v1') ?? '[]'")) || "[]");
const sortLines = afterSort.filter((entry) => entry?.kind === "sort");
check(
  "a header click records the sort",
  sortLines.length > 0 && /amount/.test(sortLines[0].detail),
  sortLines[0]?.detail ?? "no sort entry",
);

// The export menu must say how many rows it will write, matching the status bar.
const counted = await evaluate(`(() => {
  const opener = document.querySelector('.quick-export > button');
  if (!opener) return '';
  opener.click();
  return '';
})()`);
await sleep(300);
const exportLabel = await evaluate(`([...document.querySelectorAll('.quick-export-list [role=menuitem]')]
  .map((node) => node.textContent.trim())
  .find((text) => text.startsWith('导出 CSV')) ?? '')`);
await evaluate(`(() => { const opener = document.querySelector('.quick-export > button'); if (opener) opener.click(); return true; })()`);
await sleep(200);
console.log(`export label="${exportLabel}" counted="${counted}"`);
check(
  "the export menu says how many rows it will write",
  /导出 CSV（[\d,]+ 行）/.test(exportLabel),
  exportLabel || "no label",
);

// A filter that matches nothing must refuse the export instead of writing an empty file.
await evaluate(`localStorage.setItem('csvx.view.v1', JSON.stringify({ ${JSON.stringify(SHEET)}: { where: 'city=NoSuchCity', order: '' } }))`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1800);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "empty grid");
await waitFor(
  `(document.querySelector('.table-footer')?.textContent ?? '').includes('共 0 行')`,
  "empty row count",
  20000,
);
await evaluate(`(() => {
  window.__csvxEmptyOpened = [];
  const opener = window.open;
  window.open = (url) => { window.__csvxEmptyOpened.push(String(url ?? "")); return null; };
  const trigger = document.querySelector('.quick-export > button');
  if (trigger) trigger.click();
  return true;
})()`);
await sleep(300);
const emptyLabel = await evaluate(`([...document.querySelectorAll('.quick-export-list [role=menuitem]')]
  .map((node) => node.textContent.trim())
  .find((text) => text.startsWith('导出 CSV')) ?? '')`);
// Every file format must refuse, not just CSV.
const formats = await evaluate(`(() => {
  const opened = [];
  const names = [];
  for (const label of ['导出 CSV（GBK）', '导出 CSV', '导出 TSV', '导出 xlsx', '导出 JSON', '导出 NDJSON']) {
    const trigger = document.querySelector('.quick-export > button');
    if (trigger) trigger.click();
    const item = [...document.querySelectorAll('.quick-export-list [role=menuitem]')]
      .find((node) => node.textContent.trim().startsWith(label));
    if (item) { names.push(label); item.click(); }
  }
  return { names, opened: window.__csvxEmptyOpened.length };
})()`);
console.log(`empty view formats=${JSON.stringify(formats.names)} opened=${formats.opened}`);
check("all six file exports are offered", formats.names.length === 6, JSON.stringify(formats.names));
check("none of the six starts a download on an empty view", formats.opened === 0, String(formats.opened));
await sleep(600);
const emptyNotice = await evaluate(`document.querySelector('.workbench > .notice')?.textContent?.trim() ?? ''`);
const emptyOutcome = { opened: (await evaluate("window.__csvxEmptyOpened.length")) ?? 0, label: emptyLabel };
await evaluate("(() => { window.__csvxEmptyOpened = []; return true; })()");
console.log(`empty view: opened=${emptyOutcome.opened} label="${emptyOutcome.label}" notice="${emptyNotice}"`);
check(
  "an empty view does not start a download",
  emptyOutcome.opened === 0,
  String(emptyOutcome.opened),
);
check(
  "the refusal explains itself",
  /没有任何行/.test(emptyNotice),
  emptyNotice || "no notice",
);

// The previous step left an empty view; this one needs rows, so clear it first.
await evaluate(`localStorage.setItem('csvx.view.v1', JSON.stringify({ ${JSON.stringify(SHEET)}: { where: '', order: '' } }))`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1800);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "grid before double click");
await waitFor(
  `!(document.querySelector('.table-footer')?.textContent ?? '').includes('共 0 行')`,
  "rows before double click",
  20000,
);

// Double-clicking 导出 must start one download, and the status bar must say it is busy., and the status bar must say it is busy.
await evaluate(`(() => {
  window.__csvxDupOpened = [];
  const opener = window.open;
  window.open = (url) => { window.__csvxDupOpened.push(String(url ?? "")); return null; };
  window.__csvxRestoreOpen = () => { window.open = opener; };
  return true;
})()`);
await evaluate(`(() => {
  const trigger = document.querySelector('.quick-export > button');
  if (trigger) trigger.click();
  return true;
})()`);
await sleep(250);
await evaluate(`(() => {
  const item = [...document.querySelectorAll('.quick-export-list [role=menuitem]')]
    .find((node) => node.textContent.trim().startsWith('导出 CSV（'));
  if (item) { item.click(); item.click(); }
  return true;
})()`);
await sleep(400);
const busyLabel = await evaluate(`([...document.querySelectorAll('.table-footer .cell-status-field')]
  .map((node) => node.textContent.trim())
  .find((text) => text.startsWith('正在导出')) ?? '')`);
await sleep(1400);
const dupOpened = await evaluate("window.__csvxDupOpened.length");
const doneLabel = await evaluate(`([...document.querySelectorAll('.table-footer .cell-status-field, .table-footer .link-button')]
  .map((node) => node.textContent.trim())
  .find((text) => text.startsWith('已开始下载') || text.startsWith('已导出')) ?? '')`);
console.log(`after export: opened=${dupOpened} done="${doneLabel}"`);
check("the export ends with a line the user can read", /已开始下载|已导出/.test(doneLabel), doneLabel || "no line");

// The line must carry the request that produced the file, so it can be repeated.
const stored = JSON.parse((await evaluate("localStorage.getItem('csvx.activity.v1') ?? '[]'")) || "[]");
const exportEntry = stored.find((entry) => entry?.kind === "export");
console.log(`export request in log: ${String(exportEntry?.url ?? "").slice(0, 100)}`);
check(
  "the log keeps the export request",
  typeof exportEntry?.url === "string" && exportEntry.url.includes("/export?") && exportEntry.url.includes("apply-edits=1"),
  String(exportEntry?.url ?? "no url"),
);
const copied = await evaluate(`(() => {
  const node = [...document.querySelectorAll('.table-footer .link-button')]
    .find((button) => /已开始下载|已导出/.test(button.textContent ?? ''));
  if (node) { node.click(); return true; }
  return false;
})()`);
await sleep(400);
const copyNotice = await evaluate(`document.querySelector('.workbench > .notice')?.textContent?.trim() ?? ''`);
console.log(`copy click=${copied} notice="${copyNotice}"`);
check(
  "clicking the line offers the command",
  copied && /导出命令|复制失败/.test(copyNotice),
  copyNotice || "no notice",
);
await evaluate("window.__csvxRestoreOpen?.()");
console.log(`double-click: opened=${dupOpened} busy="${busyLabel}"`);
check("a double click starts one download", dupOpened === 1, String(dupOpened));
check("the status bar says the export is running", /正在导出/.test(busyLabel), busyLabel || "no label");

// Clearing the log is two clicks: the first explains, the second empties it.
const beforeClear = await evaluate("(JSON.parse(localStorage.getItem('csvx.activity.v1') ?? '[]')).length");
await evaluate(`(() => {
  const button = [...document.querySelectorAll('.menubar-row .menu > button')]
    .find((node) => node.textContent.trim() === '视图');
  if (button) button.click();
  return true;
})()`);
await sleep(250);
await evaluate(`(() => {
  const item = [...document.querySelectorAll('.menu-list .menu-item')]
    .find((node) => node.textContent.trim().startsWith('清空操作记录'));
  if (item) item.click();
  return true;
})()`);
await sleep(300);
const firstNotice = await evaluate(`document.querySelector('.workbench > .notice')?.textContent?.trim() ?? ''`);
const afterFirst = await evaluate("(JSON.parse(localStorage.getItem('csvx.activity.v1') ?? '[]')).length");
await evaluate(`(() => {
  const button = [...document.querySelectorAll('.menubar-row .menu > button')]
    .find((node) => node.textContent.trim() === '视图');
  if (button) button.click();
  return true;
})()`);
await sleep(250);
await evaluate(`(() => {
  const item = [...document.querySelectorAll('.menu-list .menu-item')]
    .find((node) => node.textContent.trim().startsWith('清空操作记录'));
  if (item) item.click();
  return true;
})()`);
await sleep(400);
const afterSecond = await evaluate("(JSON.parse(localStorage.getItem('csvx.activity.v1') ?? '[]')).length");
console.log(`clear: before=${beforeClear} first=${afterFirst} second=${afterSecond} notice="${firstNotice}"`);
check("the first click only warns", afterFirst === beforeClear && /再点一次/.test(firstNotice), firstNotice || "no notice");
check("the second click empties the log", afterSecond === 0 && beforeClear > 0, `${beforeClear}→${afterSecond}`);

// The cursor cell must be visible: a click marks it with its own ring, and the ring
// is drawn with a shadow so the row height does not change.
await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[2];
  cell.click();
  return true;
})()`);
await sleep(400);
const selectedLook = await evaluate(`(() => {
  const cell = document.querySelector('.grid td.cell-selected');
  if (!cell) return { found: false };
  const style = getComputedStyle(cell);
  return {
    found: true,
    shadow: style.boxShadow,
    height: Math.round(cell.getBoundingClientRect().height),
  };
})()`);
console.log(`selection look: ${JSON.stringify(selectedLook)}`);
check("the cursor cell is marked", selectedLook.found === true, JSON.stringify(selectedLook));
check(
  "the mark is drawn without changing the box",
  selectedLook.found === true && /inset/.test(String(selectedLook.shadow)),
  String(selectedLook.shadow),
);

// Jumping to the end must leave the sheet still: no bounce, last row fully visible.
await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  wrap.focus();
  return true;
})()`);
await send("Input.dispatchKeyEvent", { type: "keyDown", key: "End", code: "End", windowsVirtualKeyCode: 35, modifiers: 2 });
await sleep(900);
const endState1 = await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  const last = [...document.querySelectorAll('.grid tbody tr:not(.spacer)')].pop();
  const rect = last?.getBoundingClientRect();
  const box = wrap?.getBoundingClientRect();
  const cells = last ? [...last.children].map((cell) => cell.textContent.trim()) : [];
  return {
    scrollTop: Math.round(wrap?.scrollTop ?? -1),
    atBottom: wrap ? wrap.scrollTop + wrap.clientHeight >= wrap.scrollHeight - 2 : false,
    lastVisible: Boolean(rect && box && rect.bottom <= box.bottom + 2 && rect.top >= box.top - 2),
    lastText: cells.slice(0, 2).join("|"),
    rowHeight: document.querySelector('.grid tbody tr:not(.spacer)')?.getBoundingClientRect().height ?? 0,
    lastBottom: rect ? Math.round(rect.bottom - (box?.bottom ?? 0)) : null,
    scrollHeight: wrap?.scrollHeight ?? 0,
    clientHeight: wrap?.clientHeight ?? 0,
  };
})()`);
await sleep(600);
const endState2 = await evaluate(`Math.round(document.querySelector('.grid-wrap.virtual')?.scrollTop ?? -1)`);
console.log(`end: scrollTop=${endState1.scrollTop}->${endState2} atBottom=${endState1.atBottom} last="${endState1.lastVisible}" row="${endState1.lastText}" geometry=${JSON.stringify({ rowHeight: endState1.rowHeight, lastBottom: endState1.lastBottom, scrollHeight: endState1.scrollHeight, clientHeight: endState1.clientHeight })}`);
check("jumping to the end does not bounce", endState1.scrollTop === endState2, `${endState1.scrollTop} -> ${endState2}`);
check("the last row is fully visible", endState1.atBottom && endState1.lastVisible, JSON.stringify(endState1));

// The density switch changes the real row height; the scroll maths must follow it.
await evaluate(`(() => {
  const button = [...document.querySelectorAll('.menubar-row .menu > button')]
    .find((node) => node.textContent.trim() === '视图');
  if (button) button.click();
  return true;
})()`);
await sleep(250);
await evaluate(`(() => {
  const item = [...document.querySelectorAll('.menu-list .menu-item')]
    .find((node) => node.textContent.trim().startsWith('紧凑 / 舒适行高'));
  if (item) item.click();
  return true;
})()`);
await sleep(700);
const denseState = await evaluate(`(() => {
  const row = document.querySelector('.grid tbody tr:not(.spacer)');
  return { height: row ? Math.round(row.getBoundingClientRect().height) : 0 };
})()`);
await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  wrap.focus();
  return true;
})()`);
await send("Input.dispatchKeyEvent", { type: "keyDown", key: "End", code: "End", windowsVirtualKeyCode: 35, modifiers: 2 });
await sleep(900);
const denseEnd = await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  const last = [...document.querySelectorAll('.grid tbody tr:not(.spacer)')].pop();
  const rect = last?.getBoundingClientRect();
  const box = wrap?.getBoundingClientRect();
  return {
    atBottom: wrap ? wrap.scrollTop + wrap.clientHeight >= wrap.scrollHeight - 2 : false,
    visible: Boolean(rect && box && rect.bottom <= box.bottom + 2),
  };
})()`);
console.log(`density switch: rowHeight=${denseState.height} atBottom=${denseEnd.atBottom} lastVisible=${denseEnd.visible}`);
check("the density switch resizes rows", denseState.height > 0, String(denseState.height));
check("the last row stays visible after a density change", denseEnd.atBottom && denseEnd.visible, JSON.stringify(denseEnd));

// Moving right must bring the column into view: a wide sheet is opened on its own
// file so the grid actually overflows horizontally.
const wideSheet = `${BASE_SHEET.replace(/\.csv$/, "")}-wide-${Date.now()}.csv`;
const wideHeader = Array.from({ length: 24 }, (_, index) => `col_${index + 1}`).join(",");
await fs.writeFile(
  `${root}/${wideSheet}`,
  `${wideHeader}\n${Array.from({ length: 30 }, () => Array.from({ length: 24 }, (_, i) => `v${i}`).join(",")).join("\n")}\n`,
);
await evaluate(`localStorage.setItem('csvx.view.v1', JSON.stringify({ ${JSON.stringify(wideSheet)}: { where: '', order: '' } }))`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1500);
await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
await sleep(250);
await evaluate(`(() => {
  const row = [...document.querySelectorAll('.settings-panel .settings-row')]
    .find((node) => node.textContent.includes('打开表格'));
  const select = row.querySelector('select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(select, ${JSON.stringify(wideSheet)});
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await sleep(1500);
await evaluate(`(() => { if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click(); return true; })()`);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "wide grid");
await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  wrap.focus();
  wrap.scrollLeft = 0;
  return true;
})()`);
await send("Input.dispatchKeyEvent", { type: "keyDown", key: "ArrowRight", code: "ArrowRight", windowsVirtualKeyCode: 39 });
await sleep(300);
for (let step = 0; step < 16; step += 1) {
  await send("Input.dispatchKeyEvent", { type: "keyDown", key: "ArrowRight", code: "ArrowRight", windowsVirtualKeyCode: 39 });
  await sleep(60);
}
await sleep(500);
const wideState = await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  const cell = document.querySelector('.grid td.cell-selected');
  const rect = cell?.getBoundingClientRect();
  const box = wrap?.getBoundingClientRect();
  return {
    scrollLeft: Math.round(wrap?.scrollLeft ?? -1),
    visible: Boolean(rect && box && rect.left >= box.left - 1 && rect.right <= box.right + 1),
  };
})()`);
console.log(`wide sheet: scrollLeft=${wideState.scrollLeft} visible=${wideState.visible}`);
check("moving right scrolls the column into view", wideState.scrollLeft > 0, String(wideState.scrollLeft));
check("the cursor cell stays visible", wideState.visible === true, String(wideState.visible));

// Changing column widths must not desync the horizontal follow: the header cells are
// the source of truth, so re-run the move after a width change and check again.
await evaluate(`(() => {
  const button = [...document.querySelectorAll('.menubar-row .menu > button')]
    .find((node) => node.textContent.trim() === '视图');
  if (button) button.click();
  return true;
})()`);
await sleep(250);
const autofitClicked = await evaluate(`(() => {
  const item = [...document.querySelectorAll('.menu-list .menu-item')]
    .find((node) => node.textContent.trim().startsWith('全部列自适应'));
  if (!item) return false;
  item.click();
  return true;
})()`);
await sleep(900);
const widthBefore = await evaluate(`Math.round(document.querySelector('.grid thead th:nth-child(3)')?.getBoundingClientRect().width ?? 0)`);
// the menu may still own the keyboard: close it before handing focus to the grid
await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
await sleep(200);
const focusOk = await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  wrap.focus();
  wrap.scrollLeft = 0;
  return document.activeElement === wrap;
})()`);
// walk back to the first column, then come forward again
for (let step = 0; step < 30; step += 1) {
  await send("Input.dispatchKeyEvent", { type: "keyDown", key: "ArrowLeft", code: "ArrowLeft", windowsVirtualKeyCode: 37 });
  await sleep(30);
}
await sleep(300);
for (let step = 0; step < 14; step += 1) {
  await send("Input.dispatchKeyEvent", { type: "keyDown", key: "ArrowRight", code: "ArrowRight", windowsVirtualKeyCode: 39 });
  await sleep(60);
}
await sleep(500);
const afterAutofit = await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  const cell = document.querySelector('.grid td.cell-selected');
  const rect = cell?.getBoundingClientRect();
  const box = wrap?.getBoundingClientRect();
  return {
    scrollLeft: Math.round(wrap?.scrollLeft ?? -1),
    visible: Boolean(rect && box && rect.left >= box.left - 1 && rect.right <= box.right + 1),
    width: Math.round(document.querySelector('.grid thead th:nth-child(3)')?.getBoundingClientRect().width ?? 0),
  };
})()`);
console.log(`width change: autofit=${autofitClicked} focus=${focusOk} width=${widthBefore}->${afterAutofit.width} scrollLeft=${afterAutofit.scrollLeft} visible=${afterAutofit.visible}`);
check("the width change is applied", afterAutofit.width > 0, String(afterAutofit.width));
check("the follow still works after a width change", afterAutofit.scrollLeft > 0 && afterAutofit.visible, JSON.stringify(afterAutofit));

// A manually chosen width is the other way columns change size: a headless drag is not
// reproducible, so the width is seeded through the same store the drag writes to.
const seededWidths = await evaluate(`(() => {
  const store = JSON.parse(localStorage.getItem('csvx.widths.v1') ?? '{}');
  store[${JSON.stringify(wideSheet)}] = { col_1: 260, col_2: 240 };
  localStorage.setItem('csvx.widths.v1', JSON.stringify(store));
  return store[${JSON.stringify(wideSheet)}];
})()`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1800);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "wide grid after widths");
const widthNow = await evaluate(`Math.round(document.querySelector('.grid thead th:nth-child(3)')?.getBoundingClientRect().width ?? 0)`);
await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  wrap.focus();
  return true;
})()`);
for (let step = 0; step < 30; step += 1) {
  await send("Input.dispatchKeyEvent", { type: "keyDown", key: "ArrowLeft", code: "ArrowLeft", windowsVirtualKeyCode: 37 });
  await sleep(30);
}
await sleep(300);
for (let step = 0; step < 26; step += 1) {
  await send("Input.dispatchKeyEvent", { type: "keyDown", key: "ArrowRight", code: "ArrowRight", windowsVirtualKeyCode: 39 });
  await sleep(50);
}
await sleep(500);
const afterWidths = await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  const cell = document.querySelector('.grid td.cell-selected');
  const rect = cell?.getBoundingClientRect();
  const box = wrap?.getBoundingClientRect();
  return {
    scrollLeft: Math.round(wrap?.scrollLeft ?? -1),
    visible: Boolean(rect && box && rect.left >= box.left - 1 && rect.right <= box.right + 1),
  };
})()`);
console.log(`manual widths: seeded=${JSON.stringify(seededWidths)} col2=${widthNow} scrollLeft=${afterWidths.scrollLeft} visible=${afterWidths.visible}`);
check("a manual column width is applied", widthNow >= 200, String(widthNow));
check("the follow still works with manual widths", afterWidths.scrollLeft > 0 && afterWidths.visible, JSON.stringify(afterWidths));

// A sheet wider than the viewport must say that more columns exist, and stop saying it
// once they are on screen.
const cueStart = await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  wrap.scrollLeft = 0;
  return {
    right: wrap.dataset.moreRight,
    left: wrap.dataset.moreLeft,
    hint: wrap.dataset.overflowHint ?? '',
  };
})()`);
await sleep(400);
const cueAtStart = await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  return { right: wrap.dataset.moreRight, left: wrap.dataset.moreLeft, hint: wrap.dataset.overflowHint ?? '' };
})()`);
await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  wrap.scrollLeft = wrap.scrollWidth;
  return true;
})()`);
await sleep(500);
const cueAtEnd = await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  return { right: wrap.dataset.moreRight, left: wrap.dataset.moreLeft, hint: wrap.dataset.overflowHint ?? '' };
})()`);
console.log(`overflow cue: start=${JSON.stringify(cueAtStart)} end=${JSON.stringify(cueAtEnd)} (raw=${JSON.stringify(cueStart)})`);
check("a wide sheet says the right edge hides columns", cueAtStart.right === "true" && /右侧还有更多列/.test(cueAtStart.hint), JSON.stringify(cueAtStart));
check("the cue clears when the end is reached", cueAtEnd.right === "false" && cueAtEnd.left === "true", JSON.stringify(cueAtEnd));

// The cue is not just data: an arrow is drawn on the edge that hides columns, and it
// must not swallow clicks meant for the cell underneath.
await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  wrap.scrollLeft = 0;
  return true;
})()`);
await sleep(400);
const cueRight = await evaluate(`(() => {
  const cue = document.querySelector('.overflow-cue.right');
  if (!cue) return null;
  const style = getComputedStyle(cue);
  const wrap = document.querySelector('.grid-wrap.virtual');
  const rect = cue.getBoundingClientRect();
  const box = wrap.getBoundingClientRect();
  return {
    text: cue.textContent.trim(),
    pointer: style.pointerEvents,
    inside: rect.right <= box.right + 2 && rect.bottom <= box.bottom + 2,
  };
})()`);
await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  wrap.scrollLeft = wrap.scrollWidth;
  return true;
})()`);
await sleep(500);
const cueAtEndVisual = await evaluate(`(() => ({
  right: Boolean(document.querySelector('.overflow-cue.right')),
  left: Boolean(document.querySelector('.overflow-cue.left')),
}))()`);
console.log(`cue arrow: ${JSON.stringify(cueRight)} at-end=${JSON.stringify(cueAtEnd)}`);
check("the right edge shows an arrow", cueRight !== null && cueRight.text.length > 0, JSON.stringify(cueRight));
check("the arrow does not catch clicks", cueRight?.pointer === "none", String(cueRight?.pointer));
check("the arrow stays inside the grid", cueRight?.inside === true, JSON.stringify(cueRight));
check("the arrow goes away at the end", cueAtEndVisual.right === false && cueAtEndVisual.left === true, JSON.stringify(cueAtEnd));

// A real drag, through the browser's own input pipeline: the synthetic MouseEvent
// version could not move the handle, so this is the only coverage of the real gesture.
await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  wrap.scrollLeft = 0;
  return true;
})()`);
await sleep(400);
const dragTarget = await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  const box0 = wrap.getBoundingClientRect();
  const heads = [...document.querySelectorAll('.grid thead th')];
  const index = heads.findIndex((th) => {
    const handle = th.querySelector('.col-resize');
    if (!handle) return false;
    const rect = handle.getBoundingClientRect();
    return rect.left > box0.left + 40 && rect.right < box0.right - 60;
  });
  if (index < 0) return null;
  const th = heads[index];
  const handle = th.querySelector('.col-resize');
  const rect = handle.getBoundingClientRect();
  const x = Math.round(rect.left + rect.width / 2);
  const y = Math.round(rect.top + rect.height / 2);
  const hit = document.elementFromPoint(x, y);
  const scan = [];
  for (let dx = -6; dx <= 4; dx += 1) {
    const node = document.elementFromPoint(Math.round(rect.right) + dx, y);
    scan.push(String(dx) + ':' + (node ? String(node.className || node.tagName).slice(0, 18) : 'none'));
  }
  return {
    rect: { left: Math.round(rect.left), right: Math.round(rect.right), width: Math.round(rect.width), height: Math.round(rect.height) },
    scan,
    index,
    x,
    y,
    before: Math.round(th.getBoundingClientRect().width),
    hit: hit ? String(hit.tagName + '.' + (hit.className || '')).slice(0, 40) : 'none',
    isHandle: hit === handle,
  };
})()`);
let dragAfter = null;
if (dragTarget) {
  const { x, y } = dragTarget;
  // `buttons: 1` matters: without it Chrome sends a press with no button held and the
  // resize handler never sees a drag.
  await send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", buttons: 1, clickCount: 1 });
  await sleep(120);
  await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: x + 40, y, button: "left", buttons: 1 });
  await sleep(120);
  await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: x + 110, y, button: "left", buttons: 1 });
  await sleep(120);
  await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: x + 160, y, button: "left", buttons: 1 });
  await sleep(120);
  await send("Input.dispatchMouseEvent", { type: "mouseReleased", x: x + 160, y, button: "left", buttons: 0, clickCount: 1 });
  await sleep(600);
  dragAfter = await evaluate(`(() => {
    const heads = [...document.querySelectorAll('.grid thead th')];
    const th = heads[${dragTarget.index}];
    return th ? Math.round(th.getBoundingClientRect().width) : -1;
  })()`);
}
console.log(`pointer drag: target=${JSON.stringify(dragTarget)} after=${dragAfter}`);
check("a real pointer drag widens the column", Boolean(dragTarget) && dragAfter > dragTarget.before + 20, `${dragTarget?.before}->${dragAfter}`);

// A sorted view is editable now; the write must land on the file row that was shown,
// not on page position 0. Own sheet, opened explicitly (see the note in 区 HF).
const sortedWriteSheet = `${BASE_SHEET.replace(/\.csv$/, "")}-sortedwrite-${Date.now()}.csv`;
await fs.copyFile(`${root}/${BASE_SHEET}`, `${root}/${sortedWriteSheet}`);
await evaluate(`(() => {
  const views = JSON.parse(localStorage.getItem('csvx.view.v1') ?? '{}');
  views[${JSON.stringify(sortedWriteSheet)}] = { where: '', order: 'amount:desc' };
  localStorage.setItem('csvx.view.v1', JSON.stringify(views));
  return true;
})()`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1600);
await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
await sleep(250);
await evaluate(`(() => {
  const row = [...document.querySelectorAll('.settings-panel .settings-row')]
    .find((node) => node.textContent.includes('打开表格'));
  const select = row.querySelector('select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(select, ${JSON.stringify(sortedWriteSheet)});
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await sleep(1600);
await evaluate(`(() => { if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click(); return true; })()`);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "sorted write grid");
const sortedWritePage = await (
  await fetch(`${API}/rows?path=${encodeURIComponent(sortedWriteSheet)}&order=amount:desc&start=0&count=3&rowIds=1`)
).json();
const sortedWriteIds = sortedWritePage.rowIds ?? [];
const sortedGridId = await evaluate(`(() => {
  const row = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0];
  return row ? row.children[0].textContent.trim() : '';
})()`);
console.log(`sorted write: rowIds=${JSON.stringify(sortedWriteIds)} gridId=${sortedGridId} apiId=${sortedWritePage.rows?.[0]?.[0] ?? "?"}`);
check("the sorted grid shows the same row as the API", sortedGridId === String(sortedWritePage.rows?.[0]?.[0] ?? ""), `${sortedGridId} vs ${sortedWritePage.rows?.[0]?.[0]}`);

await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[2];
  cell.click();
  cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.grid tbody input'))", "sorted write editor", 15000);
await evaluate(`(() => {
  const input = document.querySelector('.grid tbody input');
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  setter.call(input, 'sorted-write');
  input.dispatchEvent(new Event('input', { bubbles: true }));
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.preview-actions button'))", "sorted write preview", 20000);
await evaluate(`(() => {
  const button = [...document.querySelectorAll('.preview-actions button')]
    .find((node) => node.textContent.trim() === 'apply');
  if (button && !button.disabled) button.click();
  return true;
})()`);
await sleep(1600);
const sortedWriteJournal = await (await fetch(`${API}/journal?path=${encodeURIComponent(sortedWriteSheet)}`)).json();
const sortedWriteOps = (sortedWriteJournal.operations ?? []).map((op) => op.description);
const sortedWriteOp = sortedWriteOps.find((line) => line.includes('sorted-write')) ?? '';
const expectedSortedRow = (sortedWriteIds[0] ?? 0) + 1;
console.log(`sorted write journal: op="${sortedWriteOp}" expectedRow=${expectedSortedRow} all=${JSON.stringify(sortedWriteOps)}`);
check(
  "the sorted edit lands on the file row that was shown",
  new RegExp(`row ${expectedSortedRow} `).test(sortedWriteOp),
  sortedWriteOp || "no op",
);

// What the grid shows first must be what the export writes first: a sorted view that
// exports in file order would hand the user a different table than the one on screen.
// Its own sheet, opened explicitly: the tab left over from the previous step is another
// table, and comparing rows across two sheets proves nothing.
const exportSheet = `${BASE_SHEET.replace(/\.csv$/, "")}-sortedexport-${Date.now()}.csv`;
await fs.copyFile(`${root}/${BASE_SHEET}`, `${root}/${exportSheet}`);
await evaluate(`(() => {
  const views = JSON.parse(localStorage.getItem('csvx.view.v1') ?? '{}');
  views[${JSON.stringify(exportSheet)}] = { where: '', order: 'amount:desc' };
  localStorage.setItem('csvx.view.v1', JSON.stringify(views));
  return true;
})()`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1600);
await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
await sleep(250);
await evaluate(`(() => {
  const row = [...document.querySelectorAll('.settings-panel .settings-row')]
    .find((node) => node.textContent.includes('打开表格'));
  const select = row.querySelector('select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(select, ${JSON.stringify(exportSheet)});
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await sleep(1600);
await evaluate(`(() => { if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click(); return true; })()`);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "sorted export grid");

const sortedGridFirst = await evaluate(`(() => {
  const row = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0];
  return row ? row.children[0].textContent.trim() : '';
})()`);
await evaluate(`(() => {
  window.__csvxExportUrls = [];
  const opener = window.open;
  window.open = (url) => { window.__csvxExportUrls.push(String(url ?? "")); return null; };
  window.__csvxRestoreOpen = () => { window.open = opener; };
  return true;
})()`);
await evaluate(`(() => {
  const trigger = document.querySelector('.quick-export > button');
  if (trigger) trigger.click();
  return true;
})()`);
await sleep(300);
await evaluate(`(() => {
  const item = [...document.querySelectorAll('.quick-export-list [role=menuitem]')]
    .find((node) => node.textContent.trim().startsWith('导出 CSV（'));
  if (item) item.click();
  return true;
})()`);
await sleep(700);
const sortedExportUrl = await evaluate("window.__csvxExportUrls[0] ?? ''");
await evaluate("window.__csvxRestoreOpen?.()");
const sortedExportBody = sortedExportUrl
  ? await (await fetch(sortedExportUrl)).text()
  : "";
const sortedExportFirst = sortedExportBody.split("\n")[1]?.split(",")[0] ?? "";
console.log(`sorted export: url=${sortedExportUrl.slice(0, 90)} gridFirst=${sortedGridFirst} exportFirst=${sortedExportFirst}`);
check("the sorted export carries the order", /order=/.test(sortedExportUrl), sortedExportUrl || "no url");
check(
  "the export starts where the grid starts",
  sortedGridFirst !== "" && sortedExportFirst === sortedGridFirst,
  `${sortedGridFirst} vs ${sortedExportFirst}`,
);

// A frozen cell keeps its edge line when the cursor lands on it: the ring must not
// replace it, or the freeze looks broken.
const frozenLook = await evaluate(`(() => {
  const cell = document.querySelector('.grid tbody td:not(.row-number)');
  if (!cell) return null;
  cell.classList.add('frozen', 'cell-selected');
  const style = getComputedStyle(cell);
  const value = { shadow: style.boxShadow, position: style.position };
  cell.classList.remove('frozen', 'cell-selected');
  return value;
})()`);
console.log(`frozen cursor: ${JSON.stringify(frozenLook)}`);
check(
  "a frozen cursor cell keeps the freeze line",
  frozenLook !== null && /inset/.test(String(frozenLook.shadow)) && /1px/.test(String(frozenLook.shadow)),
  String(frozenLook?.shadow ?? "no cell"),
);

// The grid owns its keys: with focus on the sheet and no cell selected, an arrow key
// puts the cursor on the first cell; the next one moves without opening the editor.
await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  wrap.focus();
  return document.activeElement === wrap;
})()`);
const focused = await evaluate("document.activeElement?.className ?? ''");
await send("Input.dispatchKeyEvent", { type: "keyDown", key: "ArrowDown", code: "ArrowDown", windowsVirtualKeyCode: 40 });
await sleep(400);
const afterFirstKey = await evaluate("document.querySelector('.name-box')?.value ?? ''");
await send("Input.dispatchKeyEvent", { type: "keyDown", key: "ArrowDown", code: "ArrowDown", windowsVirtualKeyCode: 40 });
await sleep(400);
const afterSecondKey = await evaluate("document.querySelector('.name-box')?.value ?? ''");
const editorOpen = await evaluate("Boolean(document.querySelector('.grid tbody input'))");
console.log(`grid keys: focus="${focused}" first=${afterFirstKey} second=${afterSecondKey} editor=${editorOpen}`);
check("the sheet can take focus", /grid-wrap/.test(focused), focused || "not focused");
check("an arrow key starts the selection", afterFirstKey !== "", afterFirstKey || "no address");
check("the next arrow moves the selection", afterSecondKey !== afterFirstKey, `${afterFirstKey}→${afterSecondKey}`);
check("moving never opens the editor", !editorOpen, String(editorOpen));
// Enter is the deliberate way into the editor.
await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
await sleep(500);
const enterOpens = await evaluate("Boolean(document.querySelector('.grid tbody input'))");
await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
await sleep(300);
check("Enter opens the editor", enterOpens === true, String(enterOpens));

// Navigation keys are defined on a long sheet: Ctrl+End lands on the last row,
// Ctrl+Home on the first, PageDown moves by whole visible rows. The grid moves the
// selection from the cell editor, so the keys are dispatched while it is open.
const navSheet = `${BASE_SHEET.replace(/\.csv$/, "")}-nav-${Date.now()}.csv`;
await fs.copyFile(`${root}/${BASE_SHEET}`, `${root}/${navSheet}`);
await evaluate(`localStorage.setItem('csvx.view.v1', JSON.stringify({ ${JSON.stringify(navSheet)}: { where: '', order: '' } }))`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1500);
await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
await sleep(250);
await evaluate(`(() => {
  const row = [...document.querySelectorAll('.settings-panel .settings-row')]
    .find((node) => node.textContent.includes('打开表格'));
  const select = row.querySelector('select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(select, ${JSON.stringify(navSheet)});
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await sleep(1500);
await evaluate(`(() => { if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click(); return true; })()`);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "nav grid");
// The name box is the app's own report of the selected row: "C1", "C200".
const selectedRow = async () => {
  const address = await evaluate("document.querySelector('.name-box')?.value ?? ''");
  const digits = String(address).replace(/^[A-Z]+/, "");
  return digits === "" ? -1 : Number(digits);
};
await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[2];
  cell.click();
  cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.grid tbody input'))", "nav editor", 15000);
const row0 = await selectedRow();
const navRows = await (await fetch(`${API}/rows?path=${encodeURIComponent(navSheet)}&start=0&count=1`)).json();
const navTotal = navRows.total ?? -1;
// PageDown from the first row must land further down, not on the next row.
await send("Input.dispatchKeyEvent", { type: "keyDown", key: "PageDown", code: "PageDown", windowsVirtualKeyCode: 34 });
await sleep(700);
const afterPage = await selectedRow();
// Ctrl+End must reach the last row of the sheet. A fresh load first: once the editor
// has closed there is no key target left, so the two keys cannot share one state.
await send("Page.navigate", { url: FRONTEND });
await sleep(1500);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "nav grid again");
await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[2];
  cell.click();
  cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.grid tbody input'))", "nav editor again", 15000);
await send("Input.dispatchKeyEvent", { type: "keyDown", key: "End", code: "End", windowsVirtualKeyCode: 35, modifiers: 2 });
await sleep(900);
const afterEnd = await selectedRow();
console.log(`nav: start=${row0} total=${navTotal} pagedown=${afterPage} end=${afterEnd}`);
check("PageDown moves by more than one row", afterPage >= row0 + 2, `${row0}→${afterPage}`);
// The name box counts the header as row 1, so the last data row is total + 1.
check("Ctrl+End reaches the last row", afterEnd === navTotal + 1, `${afterEnd} vs total ${navTotal}`);

// Esc discards a staged edit and Ctrl+Enter writes it, without touching the mouse.
const keySheet = `${BASE_SHEET.replace(/\.csv$/, "")}-keys-${Date.now()}.csv`;
await fs.copyFile(`${root}/${BASE_SHEET}`, `${root}/${keySheet}`);
await evaluate(`localStorage.setItem('csvx.view.v1', JSON.stringify({ ${JSON.stringify(keySheet)}: { where: '', order: '' } }))`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1500);
await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
await sleep(250);
await evaluate(`(() => {
  const row = [...document.querySelectorAll('.settings-panel .settings-row')]
    .find((node) => node.textContent.includes('打开表格'));
  const select = row.querySelector('select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(select, ${JSON.stringify(keySheet)});
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await sleep(1500);
await evaluate(`(() => { if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click(); return true; })()`);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "key grid");
await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[2];
  cell.click();
  cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.grid tbody input'))", "key editor", 15000);
await evaluate(`(() => {
  const input = document.querySelector('.grid tbody input');
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  setter.call(input, 'esc-discard');
  input.dispatchEvent(new Event('input', { bubbles: true }));
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.preview-actions button'))", "key preview", 20000);
// the editor input keeps focus after staging; the panel's shortcuts are global, so
// move focus off the input first (the grid's own Esc would otherwise handle it)
await evaluate("document.activeElement?.blur?.(); document.body.focus(); true");
await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
await sleep(500);
const afterEsc = await evaluate(`({
  preview: Boolean(document.querySelector('.preview-actions')),
  notice: document.querySelector('.workbench > .notice')?.textContent?.trim() ?? '',
})`);
const journalAfterEsc = await (await fetch(`${API}/journal?path=${encodeURIComponent(keySheet)}`)).json();
await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[2];
  cell.click();
  cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.grid tbody input'))", "key editor again", 15000);
await evaluate(`(() => {
  const input = document.querySelector('.grid tbody input');
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  setter.call(input, 'ctrl-enter-apply');
  input.dispatchEvent(new Event('input', { bubbles: true }));
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.preview-actions button'))", "key preview again", 20000);
await evaluate("document.activeElement?.blur?.(); document.body.focus(); true");
await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13, modifiers: 2 });
await sleep(1800);
const journalAfterApply = await (await fetch(`${API}/journal?path=${encodeURIComponent(keySheet)}`)).json();
const appliedOp = journalAfterApply.operations?.[0]?.description ?? "";
console.log(`keys: esc preview=${afterEsc.preview} notice="${afterEsc.notice}" journal=${journalAfterEsc.count}→${journalAfterApply.count} op="${appliedOp}"`);
check("Esc discards the staged edit", !afterEsc.preview && /文件没有改动/.test(afterEsc.notice), afterEsc.notice || "no notice");
check("Esc writes nothing", journalAfterEsc.count === 0, String(journalAfterEsc.count));
check("Ctrl+Enter applies it", journalAfterApply.count === 1 && /ctrl-enter-apply/.test(appliedOp), appliedOp || "no op");


// Discarding a staged edit is an explicit choice with its own message.
const cancelSheet = `${BASE_SHEET.replace(/\.csv$/, "")}-cancel-${Date.now()}.csv`;
await fs.copyFile(`${root}/${BASE_SHEET}`, `${root}/${cancelSheet}`);
await evaluate(`localStorage.setItem('csvx.view.v1', JSON.stringify({ ${JSON.stringify(cancelSheet)}: { where: '', order: '' } }))`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1500);
await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
await sleep(250);
await evaluate(`(() => {
  const row = [...document.querySelectorAll('.settings-panel .settings-row')]
    .find((node) => node.textContent.includes('打开表格'));
  const select = row.querySelector('select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(select, ${JSON.stringify(cancelSheet)});
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await sleep(1500);
await evaluate(`(() => { if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click(); return true; })()`);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "cancel grid");
await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[2];
  cell.click();
  cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.grid tbody input'))", "cancel editor", 15000);
await evaluate(`(() => {
  const input = document.querySelector('.grid tbody input');
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  setter.call(input, 'cancel-me');
  input.dispatchEvent(new Event('input', { bubbles: true }));
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  return true;
})()`);
// Discarding a staged edit is an explicit choice with its own message.
await waitFor("Boolean(document.querySelector('.preview-actions button'))", "a preview to discard", 20000);
const journalBeforeCancel = await (await fetch(`${API}/journal?path=${encodeURIComponent(cancelSheet)}`)).json();
const cancelLabel = await evaluate(`(() => {
  const button = [...document.querySelectorAll('.preview-actions button')]
    .find((node) => node.textContent.includes('取消'));
  if (button) button.click();
  return button ? button.textContent.trim() : '';
})()`);
await sleep(500);
const afterCancel = await evaluate(`({
  preview: Boolean(document.querySelector('.preview-actions')),
  notice: document.querySelector('.workbench > .notice')?.textContent?.trim() ?? '',
})`);
const journalAfterCancel = await (await fetch(`${API}/journal?path=${encodeURIComponent(cancelSheet)}`)).json();
console.log(`cancel: label="${cancelLabel}" preview=${afterCancel.preview} notice="${afterCancel.notice}" journal=${journalBeforeCancel.count}→${journalAfterCancel.count}`);
check("the preview offers a cancel in the user's language", /取消/.test(cancelLabel), cancelLabel || "no label");
check("cancelling closes the preview and says the file is untouched", !afterCancel.preview && /文件没有改动/.test(afterCancel.notice), afterCancel.notice || "no notice");
check("cancelling writes nothing", journalAfterCancel.count === journalBeforeCancel.count, `${journalBeforeCancel.count}→${journalAfterCancel.count}`);

// Closing a tab with a staged edit must warn first, and only close on the second click.
const stagedSheet = `${BASE_SHEET.replace(/\.csv$/, "")}-staged-${Date.now()}.csv`;
await fs.copyFile(`${root}/${BASE_SHEET}`, `${root}/${stagedSheet}`);
await evaluate(`localStorage.setItem('csvx.view.v1', JSON.stringify({ ${JSON.stringify(stagedSheet)}: { where: '', order: '' } }))`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1500);
await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
await sleep(250);
await evaluate(`(() => {
  const row = [...document.querySelectorAll('.settings-panel .settings-row')]
    .find((node) => node.textContent.includes('打开表格'));
  const select = row.querySelector('select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(select, ${JSON.stringify(stagedSheet)});
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await sleep(1500);
await evaluate(`(() => { if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click(); return true; })()`);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "staged grid");
// stage a cell edit without applying it
await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[2];
  cell.click();
  cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.grid tbody input'))", "cell editor", 15000);
await evaluate(`(() => {
  const input = document.querySelector('.grid tbody input');
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  setter.call(input, 'staged-only');
  input.dispatchEvent(new Event('input', { bubbles: true }));
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  return true;
})()`);
await waitFor("Boolean(document.querySelector('.preview-actions button'))", "staged preview", 20000);
const tabCountBefore = await evaluate("document.querySelectorAll('.work-tabs .work-tab').length");
await evaluate(`(() => {
  const tab = [...document.querySelectorAll('.work-tabs .work-tab')]
    .find((node) => node.textContent.includes(${JSON.stringify(stagedSheet)}));
  const closer = tab?.querySelector('.work-tab-close');
  if (closer) closer.click();
  return true;
})()`);
await sleep(400);
const stageWarn = await evaluate(`document.querySelector('.close-notice')?.textContent?.trim() ?? ''`);
const tabsAfterFirst = await evaluate("document.querySelectorAll('.work-tabs .work-tab').length");
await evaluate(`(() => {
  const tab = [...document.querySelectorAll('.work-tabs .work-tab')]
    .find((node) => node.textContent.includes(${JSON.stringify(stagedSheet)}));
  const closer = tab?.querySelector('.work-tab-close');
  if (closer) closer.click();
  return true;
})()`);
await sleep(400);
const tabsAfterSecond = await evaluate("document.querySelectorAll('.work-tabs .work-tab').length");
console.log(`staged close: before=${tabCountBefore} afterFirst=${tabsAfterFirst} afterSecond=${tabsAfterSecond} notice="${stageWarn}"`);
check("the first × only warns", tabsAfterFirst === tabCountBefore && /未应用的编辑/.test(stageWarn), stageWarn || "no notice");
check("the second × closes", tabsAfterSecond === tabCountBefore - 1, `${tabsAfterFirst}→${tabsAfterSecond}`);

// Closing a tab must take that sheet's view and lock with it.
const closingSheet = `${BASE_SHEET.replace(/\.csv$/, "")}-close-${Date.now()}.csv`;
await fs.copyFile(`${root}/${BASE_SHEET}`, `${root}/${closingSheet}`);
await evaluate(`(() => {
  const views = JSON.parse(localStorage.getItem('csvx.view.v1') ?? '{}');
  views[${JSON.stringify(SHEET)}] = { where: '', order: '' };
  views[${JSON.stringify(closingSheet)}] = { where: 'city=CDMX', order: '' };
  localStorage.setItem('csvx.view.v1', JSON.stringify(views));
  const locks = JSON.parse(localStorage.getItem('csvx.locked.v1') ?? '{}');
  locks[${JSON.stringify(closingSheet)}] = true;
  localStorage.setItem('csvx.locked.v1', JSON.stringify(locks));
  return true;
})()`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1500);
// open the sheet via the settings picker so it becomes a tab
await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
await sleep(250);
await evaluate(`(() => {
  const row = [...document.querySelectorAll('.settings-panel .settings-row')]
    .find((node) => node.textContent.includes('打开表格'));
  const select = row.querySelector('select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(select, ${JSON.stringify(closingSheet)});
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await sleep(1500);
await evaluate(`(() => { if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click(); return true; })()`);
await sleep(300);
const tabsBefore = await evaluate(`(document.querySelectorAll('.work-tabs .work-tab')).length`);
const closed = await evaluate(`(() => {
  const tab = [...document.querySelectorAll('.work-tabs .work-tab')]
    .find((node) => node.textContent.includes(${JSON.stringify(closingSheet)}));
  if (!tab) return 'no tab';
  // The first button in a tab is its label; the close button has its own class.
  const closer = tab.querySelector('.work-tab-close');
  if (!closer) return 'no closer';
  closer.click();
  return 'closed';
})()`);
await sleep(500);
const afterClose = await evaluate(`(() => {
  const views = JSON.parse(localStorage.getItem('csvx.view.v1') ?? '{}');
  const locks = JSON.parse(localStorage.getItem('csvx.locked.v1') ?? '{}');
  return {
    view: Object.prototype.hasOwnProperty.call(views, ${JSON.stringify(closingSheet)}),
    lock: Object.prototype.hasOwnProperty.call(locks, ${JSON.stringify(closingSheet)}),
    keptOther: Object.prototype.hasOwnProperty.call(views, ${JSON.stringify(SHEET)}),
  };
})()`);
console.log(`close tab: tabs=${tabsBefore} result=${closed} view=${afterClose.view} lock=${afterClose.lock} other=${afterClose.keptOther}`);
check("the sheet is closed", closed === "closed", String(closed));
check("its view and lock are gone", afterClose.view === false && afterClose.lock === false, JSON.stringify(afterClose));
check("other sheets keep theirs", afterClose.keptOther === true, String(afterClose.keptOther));

// A GBK export must say so when the sheet holds a character it cannot encode.
const emojiSheet = `${BASE_SHEET.replace(/\.csv$/, "")}-emoji-${Date.now()}.csv`;
await fs.writeFile(`${root}/${emojiSheet}`, "id,city,note\n1,北京,ok\n2,上海,emoji 😀\n");
await evaluate(`localStorage.setItem('csvx.view.v1', JSON.stringify({ ${JSON.stringify(emojiSheet)}: { where: '', order: '' } }))`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1800);
await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
await sleep(250);
await evaluate(`(() => {
  const row = [...document.querySelectorAll('.settings-panel .settings-row')]
    .find((node) => node.textContent.includes('打开表格'));
  const select = row.querySelector('select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(select, ${JSON.stringify(emojiSheet)});
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await sleep(1500);
await evaluate(`(() => { if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click(); return true; })()`);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "emoji grid");
await evaluate(`(() => {
  const trigger = document.querySelector('.quick-export > button');
  if (trigger) trigger.click();
  return true;
})()`);
await sleep(300);
await evaluate(`(() => {
  const item = [...document.querySelectorAll('.quick-export-list [role=menuitem]')]
    .find((node) => node.textContent.trim().startsWith('导出 CSV（GBK）'));
  if (item) item.click();
  return true;
})()`);
await sleep(1500);
const gbkNotice = await evaluate(`document.querySelector('.workbench > .notice')?.textContent?.trim() ?? ''`);
console.log(`gbk refusal notice="${gbkNotice}"`);
check(
  "a GBK export names the cell it cannot encode",
  /第 2 行的「note」/.test(gbkNotice),
  gbkNotice || "no notice",
);

// The same record must be visible without DevTools
const hint = await evaluate(`document.querySelector('.table-footer .activity-hint')?.textContent?.trim() ?? ""`);
console.log(`status-bar hint="${hint}"`);
check(
  "the status bar shows the last action",
  hint.length > 0 && /最近：/.test(hint),
  hint || "no hint",
);

// The filter must also work *after* an edit: the sheet now has a journal, so `/rows`
// answers from a materialised copy — the row ids have to come from there.
const edited = await (
  await fetch(`${API}/rows?path=${encodeURIComponent(SHEET)}&where=${encodeURIComponent("city=CDMX")}&start=0&count=2&rowIds=1`)
).json();
console.log(`after the edit: rowIds=${JSON.stringify(edited.rowIds ?? null)}`);
check(
  "a filtered page still names its file rows after an edit",
  Array.isArray(edited.rowIds) && edited.rowIds.length === edited.rows.length && edited.rowIds.length > 0,
  JSON.stringify(edited.rowIds ?? null),
);

// A compound filter must also address the row the user sees. This runs on its own
// fresh copy: `rowIds` needs the base bytes, and a journal would switch `/rows` to
// the materialised path where the mapping is not available yet.
const compoundSheet = `${BASE_SHEET.replace(/\.csv$/, "")}-pair-${Date.now()}.csv`;
await fs.copyFile(`${root}/${BASE_SHEET}`, `${root}/${compoundSheet}`);
const compoundView = JSON.stringify({ [compoundSheet]: { where: "city=CDMX|amount>=100", order: "" } });
await evaluate(`localStorage.setItem('csvx.view.v1', ${JSON.stringify(compoundView)})`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1800);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "compound grid");
// open the fresh copy
await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
await sleep(250);
await evaluate(`(() => {
  const row = [...document.querySelectorAll('.settings-panel .settings-row')]
    .find((node) => node.textContent.includes('打开表格'));
  const select = row.querySelector('select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(select, ${JSON.stringify(compoundSheet)});
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await sleep(1500);
await evaluate(`(() => {
  if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click();
  return true;
})()`);
await waitFor(
  `(document.querySelector('.table-footer')?.textContent ?? '').includes('filtered')`,
  "compound filtered count",
  30000,
);
const compound = await (
  await fetch(`${API}/rows?path=${encodeURIComponent(compoundSheet)}&where=${encodeURIComponent("city=CDMX|amount>=100")}&start=0&count=2&rowIds=1`)
).json();
const compoundIds = compound.rowIds ?? [];
await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[2];
  cell.click();
  cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  return true;
})()`);
await sleep(500);
const compoundEditable = await evaluate("document.querySelectorAll('.grid tbody input').length");
console.log(`compound sheet=${compoundSheet} rowIds=${JSON.stringify(compoundIds)} editor=${compoundEditable}`);
check("a compound filter still maps to file rows", compoundIds.length > 0, JSON.stringify(compoundIds));
check("a compound filter allows the edit", compoundEditable === 1, String(compoundEditable));

// A sorted view used to be un-editable because no exact file row existed. The server
// now maps sorted pages back to file rows, so the same double click must open the editor
// and the write lands on the row the user sees.
const sortedPage = await (
  await fetch(`${API}/rows?path=${encodeURIComponent(compoundSheet)}&order=amount:desc&start=0&count=4&rowIds=1`)
).json();
const sortedIds = sortedPage.rowIds ?? [];
console.log(`sorted page: rowIds=${JSON.stringify(sortedIds)} first=${JSON.stringify(sortedPage.rows?.[0] ?? [])}`);
check("a sorted page reports its file rows", sortedIds.length === 4, JSON.stringify(sortedIds));
await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[2];
  cell.click();
  cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  return true;
})()`);
await sleep(700);
const sortedState = await evaluate(`({
  editor: document.querySelectorAll('.grid tbody input').length,
  notice: document.querySelector('.workbench > .notice')?.textContent?.trim() ?? '',
})`);
console.log(`sorted view: editor=${sortedState.editor} notice="${sortedState.notice}"`);
check("a sorted view allows the edit now", sortedState.editor === 1, String(sortedState.editor));
// Where the write lands is covered by the serve test `a_sorted_view_reports_the_file_row_of_each_answer`;
// driving it from this page needs its own sheet (see 区 HD).

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
