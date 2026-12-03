// Acceptance for area LC: how long a big jump takes to show the right rows.
//
// "Drag the scrollbar to 40% and nothing happens for a second" is the failure this
// measures. The clock starts when scrollTop is assigned and stops at the first paint
// where a row *from the jumped-to region* is visible — not merely "some row", because
// the rows already on screen from the old region would pass that weaker test and hide
// exactly the lag we are looking for.
//
// Prerequisites (or `node scripts/e2e_stack.mjs up`):
//   CSVX_JUMP_FRONTEND=http://127.0.0.1:4173/   (serve frontend/dist)
//   CSVX_JUMP_API=http://127.0.0.1:8808         (a csvx serve with the sheet)
//   CSVX_JUMP_CDP=http://127.0.0.1:9333        (chrome --headless --remote-debugging-port)
const FRONTEND = process.env.CSVX_JUMP_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_JUMP_API ?? "http://127.0.0.1:8808";
const CDP = process.env.CSVX_JUMP_CDP ?? "http://127.0.0.1:9333";
const SHEET = process.env.CSVX_JUMP_SHEET ?? "big.csv";
// 300 ms is the number in the roadmap item: past it the jump reads as a hang.
const BUDGET_MS = Number(process.env.CSVX_JUMP_BUDGET_MS ?? "300");

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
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
  const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
  return result.result.value;
}
async function waitFor(expression, label, timeoutMs = 60000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (await evaluate(expression)) return true;
    await sleep(150);
  }
  throw new Error(`timeout waiting for ${label}`);
}

await send("Page.enable");
await send("Runtime.enable");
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
await sleep(1500);

// Open the sheet through the settings dialog, the way a user would. Folded into a
// function because the horizontal probe reloads once (to plant frozen columns) and
// then has to open the same sheet again.
async function openSheet(sheet) {
  await evaluate(`(() => {
    const button = document.querySelector('.settings-button');
    if (button) button.click();
    return true;
  })()`);
  await sleep(400);
  const offered = await evaluate(`(() => {
    const row = [...document.querySelectorAll('.settings-panel .settings-row')]
      .find((node) => node.textContent.includes('打开表格'));
    const select = row?.querySelector('select');
    if (!select) return false;
    const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
    setter.call(select, ${JSON.stringify(sheet)});
    select.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  })()`);
  await sleep(1500);
  await evaluate(`(() => {
    const panel = document.querySelector('.settings-panel');
    if (panel) document.querySelector('.settings-button')?.click();
    return true;
  })()`);
  await waitFor(
    "Boolean(document.querySelector('.grid-wrap.virtual table.grid tbody tr:not(.spacer)'))",
    "body rows",
  );
  await sleep(600);
  return offered;
}

const opened = await openSheet(SHEET);
check(`the settings dialog offers ${SHEET}`, opened === true);

const grid = await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  const row = wrap.querySelector('table.grid tbody tr:not(.spacer)');
  const status = document.querySelector('.status-bar')?.textContent ?? '';
  return {
    scrollHeight: wrap.scrollHeight,
    clientHeight: wrap.clientHeight,
    rowHeight: row ? Math.round(row.getBoundingClientRect().height * 10) / 10 : null,
    status: status.slice(0, 80),
  };
})()`);
const totalRows = grid.rowHeight ? Math.round(grid.scrollHeight / grid.rowHeight) : 0;
console.log(`\nsheet: ${JSON.stringify({ ...grid, rows: totalRows })}`);
check("the sheet reports at least a screenful of rows", totalRows > grid.clientHeight / 24, `${totalRows} rows`);

// A jump is one scrollTop assignment, then we watch paints until a row from the
// destination is on screen. `expected` is the 1-based row number the top of the
// viewport should land on, read from the row-number cell every row carries.
const jump = (fraction) =>
  evaluate(`new Promise((resolve) => {
    const wrap = document.querySelector('.grid-wrap.virtual');
    const table = wrap.querySelector('table.grid');
    const rows = () => [...table.querySelectorAll('tbody tr:not(.spacer)')];
    const first = rows()[0];
    const rowHeight = first ? first.getBoundingClientRect().height : 24;
    const max = Math.max(0, wrap.scrollHeight - wrap.clientHeight);
    const targetTop = Math.round(max * ${fraction});
    const expected = Math.floor(targetTop / rowHeight) + 1;
    const number = (tr) => {
      const cell = tr.querySelector('td');
      if (!cell) return null;
      const digits = String(cell.textContent).replace(/[^0-9]/g, '');
      return digits ? Number(digits) : null;
    };
    const inView = (tr, box) => {
      const b = tr.getBoundingClientRect();
      return b.height > 0 && b.bottom > box.top + 1 && b.top < box.bottom - 1;
    };
    // 80 rows of tolerance: a stale window is hundreds of rows away, so this still
    // tells "the destination painted" from "the old rows are still up".
    const near = (n) => n !== null && Math.abs(n - expected) <= 80;
    const started = performance.now();
    let frames = 0;
    let firstCorrectMs = null;
    wrap.scrollTop = targetTop;
    const tick = () => {
      frames += 1;
      const box = wrap.getBoundingClientRect();
      if (firstCorrectMs === null) {
        const hit = rows().find((tr) => inView(tr, box) && near(number(tr)));
        if (hit) firstCorrectMs = performance.now() - started;
      }
      const elapsed = performance.now() - started;
      if (firstCorrectMs !== null && elapsed > 1200) {
        const box2 = wrap.getBoundingClientRect();
        const visible = rows().filter((tr) => inView(tr, box2));
        const top = visible[0];
        const topBox = top ? top.getBoundingClientRect() : null;
        resolve({
          fraction: ${fraction},
          rowHeight,
          maxScroll: max,
          targetTop,
          scrollTop: Math.round(wrap.scrollTop),
          expectedRow: expected,
          firstCorrectMs: Math.round(firstCorrectMs),
          frames,
          visibleRows: visible.length,
          firstVisibleRow: top ? number(top) : null,
          firstVisibleTop: topBox ? Math.round(topBox.top - box2.top) : null,
          // Scroll anchoring used to answer a big jump by moving the scrollbar again,
          // and again: 5,000 became 789,374 in four frames and the grid went blank.
          drift: Math.round(wrap.scrollTop) - targetTop,
        });
        return;
      }
      if (elapsed > 8000) {
        resolve({ fraction: ${fraction}, expectedRow: expected, firstCorrectMs: null, timeout: true, scrollTop: Math.round(wrap.scrollTop) });
        return;
      }
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  })`);

const results = [];
for (const fraction of [0.4, 0.8, 0.15]) {
  const result = await jump(fraction);
  results.push(result);
  console.log(`jump ${Math.round(fraction * 100)}%: ${JSON.stringify(result)}`);
  check(
    `jump to ${Math.round(fraction * 100)}% paints the destination rows`,
    result.firstCorrectMs !== null,
    result.timeout ? "no destination row within 8s" : `${result.firstCorrectMs}ms`,
  );
  check(
    `jump to ${Math.round(fraction * 100)}% is under ${BUDGET_MS}ms`,
    result.firstCorrectMs !== null && result.firstCorrectMs <= BUDGET_MS,
    `${result.firstCorrectMs}ms`,
  );
  check(
    `jump to ${Math.round(fraction * 100)}% lands on row ${result.expectedRow}`,
    result.firstVisibleRow !== null && Math.abs(result.firstVisibleRow - result.expectedRow) <= 80,
    `row ${result.firstVisibleRow} at ${result.firstVisibleTop}px`,
  );
  check(
    `jump to ${Math.round(fraction * 100)}% leaves rows on screen`,
    result.visibleRows > 0,
    `${result.visibleRows} rows`,
  );
  check(
    `jump to ${Math.round(fraction * 100)}% does not drift afterwards`,
    Math.abs(result.drift ?? Infinity) <= 4,
    `drift ${result.drift}px from ${result.targetTop}`,
  );
}

const worst = Math.max(...results.map((entry) => entry.firstCorrectMs ?? Infinity));
console.log(`\nworst first-paint ${worst}ms (budget ${BUDGET_MS}ms)`);

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
