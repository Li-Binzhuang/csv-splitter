#!/usr/bin/env node
// Scroll-to-bottom benchmark for the virtual table.
//
// What it answers: how long from "the user drags to the end" to "the last row is readable",
// and whether that time is computation or frame scheduling. It prints a table and a one-line
// verdict; it does not judge whether the number is good.
//
// Prerequisites (the benchmark drives a real page, it does not fake one):
//   1. `csvx serve --root <dir with big.csv> --addr 127.0.0.1:8862`
//   2. `python3 -m http.server 4173` inside `frontend/dist` (npm run build first)
//   3. headless Chrome with --remote-debugging-port=9333
//   4. the page must already be showing the big sheet (API base set in localStorage)
//
// Usage: node frontend/scripts/bench_scroll.mjs [samples] [port]
import { setTimeout as delay } from "node:timers/promises";

const samples = Number(process.argv[2] ?? 7);
const port = process.argv[3] ?? "9333";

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
  throw new Error("no rows on screen — open the big sheet in the page first");
}

const run = await evaluate(`(async () => {
  const wrap = document.querySelector('.grid-wrap.virtual');
  const lastText = () => {
    const rows = document.querySelectorAll('.grid tbody tr:not(.spacer)');
    const last = rows[rows.length - 1];
    return last ? last.textContent.slice(0, 40) : '';
  };
  const once = () => new Promise((resolve) => {
    wrap.scrollTop = 0;
    // Two frames for React to settle at the top: capturing "before" too early compared the
    // bottom text with itself and every sample timed out.
    requestAnimationFrame(() => requestAnimationFrame(() => {
      const before = lastText();
      const t0 = performance.now();
      wrap.scrollTop = wrap.scrollHeight;
      let firstChange = null;
      let frames = 0;
      const tick = () => {
        frames += 1;
        const now = lastText();
        if (firstChange === null && now !== before) firstChange = performance.now() - t0;
        // The jump is done when the last row is not the one that was there before.
        if (now !== before) { resolve({ firstChange, done: performance.now() - t0, frames }); return; }
        if (frames > 120) { resolve({ firstChange, done: null, frames }); return; }
        requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    }));
  });
  const out = [];
  for (let i = 0; i < ${samples}; i += 1) out.push(await once());
  const mapT0 = performance.now();
  let sink = 0;
  for (let i = 0; i < 10_000; i += 1) sink += Math.floor((i / 33_000_000) * 4_999_999);
  return { samples: out, mapMs10000: performance.now() - mapT0, sink };
})()`);

const sorted = [...run.samples].sort((a, b) => (a.done ?? 1e9) - (b.done ?? 1e9));
const median = sorted[Math.floor(sorted.length / 2)];
const row = (label, value) => `${label.padEnd(26)} ${value}`;
console.log(row("样本（ms）", sorted.map((s) => (s.done === null ? "timeout" : s.done.toFixed(1))).join(" · ")));
console.log(row("中位数", median?.done === null ? "timeout" : `${median.done.toFixed(1)} ms`));
console.log(row("内容首次变化（ms）", median?.firstChange ? median.firstChange.toFixed(1) : "n/a"));
console.log(row("帧数", median?.frames ?? "n/a"));
console.log(row("一屏 DOM（行 × 列）", `${shape.rows} × ${shape.cellsPerRow}（${shape.tds} 个 td，行高 ${shape.rowHeight}px）`));
console.log(row("映射 10,000 次（ms）", run.mapMs10000.toFixed(2)));
const oneFrame = 1000 / 60;
const verdict =
  median && median.done !== null && median.done <= oneFrame * 2.5
    ? `≈ ${(median.done / oneFrame).toFixed(1)} 帧：时间花在两次提交各自的 rAF 上，不是算得慢`
    : `超出两帧（${(median.done / oneFrame).toFixed(1)} 帧），需要拆解具体环节`;
console.log(`结论（机械判据，非评价）：${verdict}`);
ws.close();
