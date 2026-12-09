#!/usr/bin/env node
// Scroll-to-bottom benchmark for the virtual table.
//
// What it answers: how long from "the user drags to the end" to "the last row is readable",
// and whether that time is computation or frame scheduling. It prints a table and a one-line
// verdict; it does not judge whether the number is good.
//
// Two traps are already paid for here; do not reintroduce them:
//   1. Polling with rAF can only notice a change at the *next* frame, so it charges the
//      measurement one extra frame (33.8 ms / 2.02 frames vs a true ~18 ms).
//   2. Row numbers are computed from `total` and appear before the cells do. Waiting for
//      "the last row changed" therefore times the cheap part: it reads 2 ms warm and misses
//      the block fetch entirely. The probe now waits for a real value from the file.
//
// Prerequisites (the benchmark drives a real page, it does not fake one):
//   1. `csvx serve --root <dir with big.csv> --addr 127.0.0.1:8862`
//   2. `python3 -m http.server 4173` inside `frontend/dist` (npm run build first)
//   3. headless Chrome with --remote-debugging-port=9333
//   4. the page must already be showing the big sheet (API base set in localStorage)
//
// "首跳" means the first measurement in this page session, not the first ever: a page that
// has already scrolled to the bottom may hold that block, so reload the page to measure a
// genuinely cold jump.
//
// Usage: node frontend/scripts/bench_scroll.mjs [samples] [port] [sentinel]
//
// The sentinel is a string that only exists in the LAST row of the fixture (a value from the
// file, not a row number: row numbers are computed from `total` and appear before the cells
// are fetched). Defaults to `user5000000`, the tail of the bundled fixture.
import { setTimeout as delay } from "node:timers/promises";

const samples = Number(process.argv[2] ?? 7);
const port = process.argv[3] ?? "9333";
const sentinel = process.argv[4] ?? "user5000000";

const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const page = list.find((entry) => entry.type === "page");
if (!page) throw new Error("no page target; start headless Chrome with --remote-debugging-port");

const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  ws.addEventListener("open", resolve, { once: true });
  ws.addEventListener("error", reject, { once: true });
});

let nextId = 0;
const pending = new Map();
ws.addEventListener("message", (event) => {
  const message = JSON.parse(event.data);
  if (!message.id || !pending.has(message.id)) return;
  const { resolve, reject } = pending.get(message.id);
  pending.delete(message.id);
  message.error ? reject(new Error(JSON.stringify(message.error))) : resolve(message.result);
});
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    nextId += 1;
    pending.set(nextId, { resolve, reject });
    ws.send(JSON.stringify({ id: nextId, method, params }));
  });
const evaluate = async (expression) => {
  const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.text);
  return result.result?.value;
};

// Optional: open the page ourselves. The benchmark used to require a human (or another script) to have
// put the big sheet on screen first, which is why it never ran in the gate. With CSVX_BENCH_PREPARE=1 it
// navigates, points the page at CSVX_BENCH_API and waits for real rows before measuring.
if (process.env.CSVX_BENCH_PREPARE === "1") {
  const url = process.env.CSVX_BENCH_URL ?? "http://127.0.0.1:4173/";
  const api = process.env.CSVX_BENCH_API ?? "";
  const sheet = process.env.CSVX_BENCH_SHEET ?? "";
  await send("Page.enable");
  // A fresh query string, not just a new hash: navigating to the same URL with a different fragment
  // does NOT reload the document, so the page keeps the API base it was compiled against and every
  // request goes to the default port. That cost a red gate run.
  const bust = `${url}${url.includes("?") ? "&" : "?"}v=${Date.now()}`;
  await send("Page.navigate", { url: bust });
  await delay(1200);
  // The first-run card covers the grid, and a benchmark that measures a covered page reports "no rows".
  await evaluate(`localStorage.setItem('csvx.apiBase', ${JSON.stringify(api)});
    localStorage.setItem('csvx.firstrun.dismissed', '1'); 'ok'`);
  // A *second* fresh query string: reusing the first one leaves the root unchanged, and a same-document
  // navigation never applies the API base that was just written.
  const reload = `${url}${url.includes("?") ? "&" : "?"}v=${Date.now()}`;
  await send("Page.navigate", { url: `${reload}#path=${encodeURIComponent(sheet)}` });
  for (let attempt = 0; attempt < 120; attempt += 1) {
    const rows = await evaluate(`document.querySelectorAll('.grid tbody tr').length`);
    if (rows > 0) break;
    if (process.env.CSVX_BENCH_DEBUG === "1" && attempt % 10 === 9) {
      console.error("waiting for rows:", await evaluate(`document.body.innerText.replace(/\\s+/g, ' ').slice(0, 120)`));
    }
    await delay(200);
  }
}

// Warm up: the first scroll pays costs the second one will not (fonts, style cache).
const shape = await evaluate(`(() => {
  const rows = document.querySelectorAll('.grid tbody tr:not(.spacer)');
  const first = rows[0];
  return {
    rows: rows.length,
    cellsPerRow: first ? first.children.length : 0,
    tds: document.querySelectorAll('.grid tbody td').length,
    rowHeight: first ? Math.round(first.getBoundingClientRect().height) : 0,
  };
})()`);
if (!shape.rows) {
  // Say what the page actually shows. "no rows on screen" sent me looking at the fixture while the page
  // was reporting 无法读取目录：cannot reach csvx serve — a wrong API base, not a missing sheet.
  const text = await evaluate(`document.body.innerText.replace(/\\s+/g, ' ').slice(0, 160)`);
  throw new Error(`no rows on screen — the page reads: ${text}`);
}

const run = await evaluate(`(async () => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  // A value that exists only in the fixture's last row — never the row number, which appears
  // before the cells are fetched.
  const dataReady = () => (document.querySelector('.grid tbody')?.textContent ?? '').includes(${JSON.stringify(sentinel)});
  const lastText = () => {
    const rows = document.querySelectorAll('.grid tbody tr:not(.spacer)');
    const last = rows[rows.length - 1];
    return last ? last.textContent.slice(0, 40) : '';
  };
  const tbody = document.querySelector('.grid tbody');
  const once = () => new Promise((resolve) => {
    const seen = performance.getEntriesByType("resource").filter((e) => e.name.includes("/rows")).length;
    wrap.scrollTop = 0;
    // Two frames for React to settle at the top: capturing "before" too early compared the
    // bottom text with itself and every sample timed out.
    requestAnimationFrame(() => requestAnimationFrame(() => {
      const before = lastText();
      const t0 = performance.now();
      const observer = new MutationObserver(() => {
        const now = lastText();
        if (now === before && !dataReady()) return;
        if (!dataReady()) return;
        // Done only when the values are on screen, not when the row numbers move.
        observer.disconnect();
        const fetched =
          performance.getEntriesByType("resource").filter((e) => e.name.includes("/rows")).length - seen;
        resolve({ done: performance.now() - t0, fetched });
      });
      observer.observe(tbody, { childList: true, subtree: true, characterData: true });
      wrap.scrollTop = wrap.scrollHeight;
      // A jump whose values never arrive is a failure, not a fast run.
      setTimeout(() => {
        observer.disconnect();
        resolve({ done: null, fetched: 0 });
      }, 5000);
    }));
  });
  const out = [];
  for (let i = 0; i < ${samples}; i += 1) out.push(await once());
  const mapT0 = performance.now();
  let sink = 0;
  for (let i = 0; i < 10_000; i += 1) sink += Math.floor((i / 33_000_000) * 4_999_999);
  return { samples: out, mapMs10000: performance.now() - mapT0, sink };
})()`);

// Split cold from warm: the first jump pays the block fetch, the rest should not.
const cold = run.samples[0];
const warm = run.samples.slice(1);
const sorted = [...warm].sort((a, b) => (a.done ?? 1e9) - (b.done ?? 1e9));
const coldRow = cold ? (cold.done === null ? "timeout" : `${cold.done.toFixed(1)} ms（取数 ${cold.fetched} 次）`) : "n/a";
const median = sorted[Math.floor(sorted.length / 2)];
const row = (label, value) => `${label.padEnd(26)} ${value}`;
console.log(row("首跳（本页首次，ms）", coldRow));
console.log(row("样本（热，ms）", sorted.map((s) => (s.done === null ? "timeout" : s.done.toFixed(1))).join(" · ")));
console.log(row("中位数", median?.done === null ? "timeout" : `${median.done.toFixed(1)} ms`));
console.log(row("帧数", median?.done === null ? "n/a" : (median.done / (1000 / 60)).toFixed(2)));
console.log(row("一屏 DOM（行 × 列）", `${shape.rows} × ${shape.cellsPerRow}（${shape.tds} 个 td，行高 ${shape.rowHeight}px）`));
console.log(row("映射 10,000 次（ms）", run.mapMs10000.toFixed(2)));
const oneFrame = 1000 / 60;
const frames = median?.done === null || median === undefined ? null : median.done / oneFrame;
const verdict =
  frames === null
    ? "测不到：跳转没有改变末行（界面没动或夹具不对）"
    : frames <= 1.3
      ? `≈ ${frames.toFixed(2)} 帧：一次提交加布局，已经贴着 60Hz 的下限，计算不是瓶颈`
      : frames <= 2.3
        ? `≈ ${frames.toFixed(2)} 帧：两次提交各等一帧，值得看能否合并`
        : `≈ ${frames.toFixed(2)} 帧：超出一个刷新周期，需要拆解具体环节`;
console.log(`结论（机械判据，非评价）：${verdict}`);
ws.close();
