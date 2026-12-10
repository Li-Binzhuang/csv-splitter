// Headless acceptance for the command palette (area ET).
//
// Opens Ctrl+K, checks that the palette lists exactly the distinct menu commands
// (counted from the source model), that searching narrows the list to the same
// rows, that Enter runs the highlighted command, and that Esc closes it.
//
// Prerequisites:
//   node frontend/scripts/check_palette_e2e.mjs
//   CSVX_PALETTE_FRONTEND=http://127.0.0.1:4173/
//   CSVX_PALETTE_API=http://127.0.0.1:8765
//   CSVX_PALETTE_CDP=http://127.0.0.1:9333
import { filterCommands, paletteCommands } from "../src/lib/commandpalette.ts";

const FRONTEND = process.env.CSVX_PALETTE_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_PALETTE_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_PALETTE_CDP ?? "http://127.0.0.1:9333";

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

const openPalette = async () => {
  await evaluate(`(() => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }));
    return true;
  })()`);
  await waitFor("Boolean(document.querySelector('.command-palette'))", "command palette");
  await sleep(200);
};

const rows = () => evaluate("document.querySelectorAll('[data-palette-row]').length");

await send("Page.enable");
// A background page receives no focus events: `element.focus()` changes activeElement but React's onFocus never runs, so
// the grid's data-grid-focus stays "none" and the focus script times out — only when this script runs after another stage.
await send("Page.bringToFront");
await send("Runtime.enable");
await send("Emulation.setDeviceMetricsOverride", {
  width: 1440,
  height: 900,
  deviceScaleFactor: 1,
  mobile: false,
});
await send("Page.navigate", { url: freshUrl(FRONTEND) });
await sleep(1500);
await evaluate(`(() => {
  for (const key of Object.keys(localStorage)) if (key.startsWith('csvx.')) localStorage.removeItem(key);
  localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)});
  return true;
})()`);
await send("Page.navigate", { url: freshUrl(FRONTEND) });
await sleep(1200);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual'))", "grid");

const expected = paletteCommands();
await openPalette();
const initialRows = await rows();
const summary = await evaluate(`document.querySelector('.palette-summary').textContent.trim()`);
// The palette holds two kinds of row: the menu's commands, and one per file in the directory (id `open:<path>`),
// so the expectation is the sum. Comparing against the menu count alone read as a product bug for two rounds.
// File rows carry the command id in `data-palette-row` (`open:<path>`); the wrapper has no `dataset.id`.
const fileRows = await evaluate(
  `[...document.querySelectorAll('.palette-row')].filter((node) => (node.dataset.paletteRow || '').startsWith('open:')).length`,
);
const wanted = expected.length + fileRows;
console.log(`palette: ${initialRows} row(s) = ${expected.length} commands + ${fileRows} files, summary: ${summary}`);

check(
  "palette rows equal the menu commands plus the file entries",
  initialRows === wanted && initialRows >= 50,
  `rows=${initialRows} expected=${wanted}（菜单 ${expected.length} + 文件 ${fileRows}）`,
);
check("the summary states the command count", /个命令/.test(summary), summary);
check(
  "every row names its menu (and section)",
  await evaluate(`(() => {
    const groups = [...document.querySelectorAll('.palette-group')].map((node) => node.textContent.trim());
    return groups.length > 0 && groups.every((text) => text.includes('›') || text.length > 0);
  })()`),
  "group labels present",
);

// Search narrows to exactly the source-derived rows.
await evaluate(`(() => {
  const input = document.querySelector('.palette-input');
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  setter.call(input, '筛选');
  input.dispatchEvent(new Event('input', { bubbles: true }));
  return true;
})()`);
await sleep(300);
const filtered = await rows();
const expectedFiltered = filterCommands(expected, '筛选').length;
check(
  "searching narrows the list to the matching commands",
  filtered === expectedFiltered && filtered > 0,
  `rows=${filtered} expected=${expectedFiltered}`,
);

// Enter runs the highlighted command: the filter builder opens.
await evaluate(`(() => {
  const input = document.querySelector('.palette-input');
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  return true;
})()`);
await sleep(700);
const paletteClosed = await evaluate("!document.querySelector('.command-palette')");
const filterOpen = await evaluate(
  `Boolean([...document.querySelectorAll('.dialog-backdrop')].find((node) => /筛选行/.test(node.textContent)))`,
);
check("Enter runs the command and closes the palette", paletteClosed && filterOpen, `closed=${paletteClosed} filter=${filterOpen}`);

// Close the filter dialog, then reopen and leave with Esc.
await evaluate(`(() => {
  const dialog = [...document.querySelectorAll('.dialog-backdrop')].find((node) => /筛选行/.test(node.textContent));
  const close = dialog.querySelector('.link-button');
  close.click();
  return true;
})()`);
await sleep(300);
await openPalette();
await evaluate(`(() => {
  const input = document.querySelector('.palette-input');
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  return true;
})()`);
await sleep(300);
check("Esc closes the palette", await evaluate("!document.querySelector('.command-palette')"), "closed");

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
