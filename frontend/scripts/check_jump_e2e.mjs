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
const SHEET = fixtureSheet("JUMP", "big.csv");
// 300 ms is the number in the roadmap item: past it the jump reads as a hang.
const BUDGET_MS = Number(process.env.CSVX_JUMP_BUDGET_MS ?? "300");

import { fixtureSheet } from "./lib/fixture.mjs";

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
  // Opening a 40 MB sheet can navigate the tab out from under an in-flight evaluate.
  // Retrying the same expression is enough: the page it lands on is the one we wanted.
  for (let attempt = 0; ; attempt += 1) {
    try {
      const result = await send("Runtime.evaluate", {
        expression,
        awaitPromise: true,
        returnByValue: true,
      });
      if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
      return result.result.value;
    } catch (problem) {
      const message = String(problem?.message ?? problem);
      if (attempt >= 3 || !message.includes("navigated or closed")) throw problem;
      await sleep(400);
    }
  }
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

// ---------------------------------------------------------------- area LD: horizontal
//
// Vertical jumps are the loud case, but a wide sheet has the same question sideways:
// drag to the far right and how long until the right-hand columns are actually painted?
// The frozen columns make it a real test rather than a no-op — they must stay pinned to
// the left edge while everything else slides under them, and they must not be counted as
// "the destination painted" (they are visible before, during and after the jump).
const columns = await evaluate(`(() => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  const heads = [...wrap.querySelectorAll('table.grid thead th[data-column]')];
  return {
    count: heads.length,
    names: heads.map((th) => th.getAttribute('data-column')),
    frozen: heads.filter((th) => th.classList.contains('frozen')).map((th) => th.getAttribute('data-column')),
    scrollWidth: wrap.scrollWidth,
    clientWidth: wrap.clientWidth,
  };
})()`);
console.log(`\nwide sheet: ${JSON.stringify(columns)}`);

if (columns.count < 8) {
  console.log(`skip the horizontal probe: ${SHEET} has ${columns.count} columns (open a wide sheet with CSVX_JUMP_SHEET)`);
} else {
  const FROZEN = columns.names.slice(0, Math.min(2, columns.count - 1));
  // Plant the frozen columns in localStorage and reload: the same path the freeze
  // dialog writes, so the probe is not testing a special test-only code path.
  await evaluate(`localStorage.setItem('csvx.frozencolumns.v1', ${JSON.stringify(JSON.stringify({ [SHEET]: FROZEN }))})`);
  await send("Page.navigate", { url: FRONTEND });
  await sleep(1500);
  const reopened = await openSheet(SHEET);
  check(`the sheet reopens with frozen columns after a reload`, reopened === true);

  // Pinning is "the frozen headings do not move while the content slides under them".
  // Their absolute left offsets are not 0 — the row-number column sits to their left —
  // so the baseline is whatever they are at scrollLeft 0, and every later jump has to
  // land on exactly the same numbers.
  const frozenBaseline = await evaluate(`(() => {
    const wrap = document.querySelector('.grid-wrap.virtual');
    wrap.scrollLeft = 0;
    const box = wrap.getBoundingClientRect();
    const frozen = new Set(${JSON.stringify(FROZEN)});
    return [...wrap.querySelectorAll('table.grid thead th[data-column]')]
      .filter((th) => frozen.has(th.getAttribute('data-column')))
      .map((th) => ({ name: th.getAttribute('data-column'), left: Math.round(th.getBoundingClientRect().left - box.left) }));
  })()`);
  console.log(`frozen baseline: ${JSON.stringify(frozenBaseline)}`);

  // `mode` says what counts as "the jump painted", because a jump has no single
  // right-hand column to look for:
  //   edge   — the last column is on screen (jump to the far right)
  //   middle — a non-frozen column appears that was not on screen before
  //   back   — the last column has left the screen (jump back to the far left)
  const hJump = (fraction, mode) =>
    evaluate(`new Promise((resolve) => {
      const wrap = document.querySelector('.grid-wrap.virtual');
      const table = wrap.querySelector('table.grid');
      const heads = () => [...table.querySelectorAll('thead th[data-column]')];
      const frozenNames = new Set(${JSON.stringify(FROZEN)});
      const max = Math.max(0, wrap.scrollWidth - wrap.clientWidth);
      const target = Math.round(max * ${fraction});
      const mode = ${JSON.stringify(mode)};
      const baseline = ${JSON.stringify(frozenBaseline)};
      const last = () => { const list = heads(); return list[list.length - 1] ?? null; };
      const inView = (th, box) => {
        if (!th) return false;
        const b = th.getBoundingClientRect();
        return b.width > 0 && b.left < box.right - 2 && b.right > box.left + 2;
      };
      const visibleNames = (box) =>
        heads().filter((th) => inView(th, box)).map((th) => th.getAttribute('data-column'));
      const beforeBox = wrap.getBoundingClientRect();
      const before = visibleNames(beforeBox);
      const frozenThs = () => heads().filter((th) => frozenNames.has(th.getAttribute('data-column')));
      const started = performance.now();
      let frames = 0;
      let firstCorrectMs = null;
      wrap.scrollLeft = target;
      const tick = () => {
        frames += 1;
        const box = wrap.getBoundingClientRect();
        if (firstCorrectMs === null) {
          if (mode === 'edge') {
            if (inView(last(), box)) firstCorrectMs = performance.now() - started;
          } else if (mode === 'middle') {
            const fresh = visibleNames(box).filter((name) => !frozenNames.has(name) && !before.includes(name));
            if (fresh.length > 0) firstCorrectMs = performance.now() - started;
          } else if (!inView(last(), box)) {
            firstCorrectMs = performance.now() - started;
          }
        }
        const elapsed = performance.now() - started;
        if (firstCorrectMs !== null && elapsed > 1200) {
          const box2 = wrap.getBoundingClientRect();
          const visible = visibleNames(box2).filter((name) => !frozenNames.has(name));
          const frozen = frozenThs().map((th) => {
            const b = th.getBoundingClientRect();
            return { name: th.getAttribute('data-column'), left: Math.round(b.left - box2.left), width: Math.round(b.width) };
          });
          const lastBox = last() ? last().getBoundingClientRect() : null;
          resolve({
            fraction: ${fraction},
            mode,
            maxScroll: max,
            targetTop: target,
            scrollTop: Math.round(wrap.scrollLeft),
            firstCorrectMs: Math.round(firstCorrectMs),
            frames,
            visibleColumns: visible.length,
            firstVisibleColumn: visible[0] ?? null,
            lastVisibleColumn: visible[visible.length - 1] ?? null,
            lastColumnRight: lastBox ? Math.round(lastBox.right - box2.left) : null,
            viewportWidth: Math.round(box2.width),
            frozen,
            pinned: frozen.every((entry, index) => baseline[index] && Math.abs(entry.left - baseline[index].left) <= 1),
            drift: Math.round(wrap.scrollLeft) - target,
          });
        } else if (elapsed > 8000) {
          resolve({ fraction: ${fraction}, mode, firstCorrectMs: null, timeout: true, scrollTop: Math.round(wrap.scrollLeft) });
        } else {
          requestAnimationFrame(tick);
        }
      };
      requestAnimationFrame(tick);
    })`);

  const hResults = [];
  for (const [fraction, mode, label] of [
    [1, "edge", "right edge"],
    [0.5, "middle", "50%"],
    [0, "back", "back to the left edge"],
  ]) {
    const result = await hJump(fraction, mode);
    hResults.push(result);
    console.log(`horizontal ${label}: ${JSON.stringify(result)}`);
    check(
      `horizontal jump to ${label} paints the destination columns`,
      result.firstCorrectMs !== null,
      result.timeout ? "nothing new within 8s" : `${result.firstCorrectMs}ms`,
    );
    check(
      `horizontal jump to ${label} is under ${BUDGET_MS}ms`,
      result.firstCorrectMs !== null && result.firstCorrectMs <= BUDGET_MS,
      `${result.firstCorrectMs}ms`,
    );
    check(
      `horizontal jump to ${label} does not drift afterwards`,
      Math.abs(result.drift ?? Infinity) <= 4,
      `drift ${result.drift}px from ${result.targetTop}`,
    );
    check(
      `horizontal jump to ${label} leaves the frozen columns pinned`,
      result.pinned === true && (result.frozen ?? []).length === FROZEN.length,
      `${JSON.stringify(result.frozen)} (baseline ${JSON.stringify(frozenBaseline)})`,
    );
  }

  const edge = hResults[0];
  check(
    "the far-right jump shows the last column",
    edge.lastVisibleColumn === columns.names[columns.names.length - 1],
    `last visible ${edge.lastVisibleColumn} (want ${columns.names[columns.names.length - 1]})`,
  );
  check(
    "the content slides under the frozen columns instead of being clipped by them",
    edge.firstVisibleColumn !== null && !FROZEN.includes(edge.firstVisibleColumn),
    `leftmost scrolling column ${edge.firstVisibleColumn} (frozen ${FROZEN.join(", ")})`,
  );
  const hWorst = Math.max(...hResults.map((entry) => entry.firstCorrectMs ?? Infinity));
  console.log(`\nworst horizontal first-paint ${hWorst}ms (budget ${BUDGET_MS}ms, ${columns.count} columns, ${FROZEN.length} frozen)`);
}

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
