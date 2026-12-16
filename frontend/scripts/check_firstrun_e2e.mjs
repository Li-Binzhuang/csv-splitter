// The first-run strip offers three buttons, and one of them silently did nothing for two rounds (统计某一列 looked the command up in
// the wrong registry). Clicking them once by hand is not a test; this is.
//
//   CSVX_FR_FRONTEND=http://127.0.0.1:4173/  CSVX_FR_API=http://127.0.0.1:8765  CSVX_FR_CDP=http://127.0.0.1:9333
import { fixtureSheet } from "./lib/fixture.mjs";

const FRONTEND = process.env.CSVX_FR_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_FR_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_FR_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("FR", "t.csv");

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const checks = [];
const check = (label, ok, detail = "") => {
  checks.push({ label, ok });
  console.log(`${ok ? "PASS" : "FAIL"} ${label}${detail ? ` — ${detail}` : ""}`);
};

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
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    id += 1;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params }));
  });
const evaluate = async (expression) => {
  const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? "evaluate failed");
  return result.result?.value;
};
/**
 * 等到某个 DOM 条件成立。
 *
 * 超时时**把现场写进错误里**：等的是什么、等了多久、屏幕上现在有哪些 dialog / 关键容器。
 * 没有这句话，一次超时只能靠人再单独跑一遍才能判断「是顺序 flake 还是真回归」——
 * 那是最贵的一种浪费（12-16 gate 里就发生过一次：单独跑 6/6 通过，但红的时候什么都看不到）。
 */
async function waitFor(expression, label, timeoutMs = 20000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (await evaluate(expression)) return true;
    await sleep(120);
  }
  const waited = Date.now() - started;
  const scene = await evaluate(`(() => {
    const dialogs = [...document.querySelectorAll('.dialog')].map((d) => ({
      cls: d.className,
      title: (d.querySelector('h2')?.textContent || '').trim().slice(0, 40),
      }));
    const drawers = document.querySelectorAll('.drawer, aside').length;
    const strip = document.querySelector('.first-run') ? 'present' : 'absent';
    const grid = document.querySelector('table.grid') ? 'present' : 'absent';
    return JSON.stringify({ dialogs, drawers, firstRunStrip: strip, grid });
  })()`).catch((error) => `<scene unreadable: ${error.message}>`);
  throw new Error(
    `timeout waiting for ${label} (${waited}ms, condition: ${expression})\n` +
    `  what is on screen now: ${scene}\n` +
    `  if this stage passes when run alone, suspect gate ordering rather than a regression`,
  );
}

let navigateSeq = 0;
const freshUrl = (url) => {
  navigateSeq += 1;
  return `${url}${url.includes("?") ? "&" : "?"}v=${Date.now()}-${navigateSeq}`;
};

await send("Page.enable");
await send("Page.bringToFront");
await send("Runtime.enable");
await send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 950, deviceScaleFactor: 1, mobile: false });
await send("Page.navigate", { url: freshUrl(FRONTEND) });
await send("Page.bringToFront");
await sleep(1200);
await evaluate(`(() => {
  for (const key of Object.keys(localStorage)) if (key.startsWith("csvx.")) localStorage.removeItem(key);
  localStorage.setItem("csvx.apiBase", ${JSON.stringify(API)});
  return true;
})()`);
await send("Page.navigate", { url: freshUrl(`${FRONTEND}#path=${encodeURIComponent(SHEET)}`) });
await send("Page.bringToFront");
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "grid");
await waitFor("Boolean(document.querySelector('.first-run'))", "first-run strip", 15000);

const stepLabels = await evaluate(`[...document.querySelectorAll('.first-run-step')].map((b) => b.textContent.trim())`);
// 原来是「恰好 3 步」；12-15 把「目录体检」加成了第 4 步，这里改成「至少 3 步 + 那一步确实在」，
// 既不挡住新增，也仍然挡住「首屏只剩 1 步」这种退化。
check("the strip offers at least three steps", stepLabels.length >= 3, stepLabels.join(" / "));
check(
  "the folder check is one of them",
  stepLabels.some((label) => label.includes("哪几张表")),
  stepLabels.join(" / "),
);

const click = (label) =>
  evaluate(`(() => {
    const button = [...document.querySelectorAll('.first-run-step')].find((b) => b.textContent.trim() === ${JSON.stringify(label)});
    if (!button) return false;
    button.click();
    return true;
  })()`);
const escape = async () => {
  await evaluate(`document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))`);
  await sleep(400);
};

// 1. Values: the filter dialog, with that column's commonest values.
await click("看看某一列有哪些取值");
await waitFor("Boolean(document.querySelector('.dialog'))", "filter dialog");
const dialogText = await evaluate(`document.querySelector('.dialog')?.innerText.replace(/\\s+/g, " ") ?? ""`);
check("看看取值 opens the filter dialog", /筛选行/.test(dialogText), dialogText.slice(0, 50));
await escape();

// 2. Stats: the shell owns this drawer, which is exactly what the old code failed to reach.
check("the strip survived the dialog", await evaluate(`Boolean(document.querySelector('.first-run'))`));
await click("统计某一列");
await waitFor("Boolean(document.querySelector('.drawer, aside'))", "stats drawer");
const drawerText = await evaluate(`document.querySelector('.drawer, aside')?.innerText.replace(/\\s+/g, " ") ?? ""`);
check("统计某一列 opens the stats drawer", /统计面板|列概况/.test(drawerText), drawerText.slice(0, 60));
await evaluate(`(() => { const close = [...document.querySelectorAll('.drawer button, aside button')].find((b) => /关闭/.test(b.textContent)); close?.click(); return true; })()`);
await sleep(500);

// 3. Small export: really downloads 1,000 rows, and says so.
await click("先导一小段看看");
await waitFor(`/已导出前/.test(document.querySelector('.notice')?.textContent ?? "")`, "export notice", 20000);
const notice = await evaluate(`document.querySelector(".notice")?.textContent ?? ""`);
check("先导一小段 reports the export", /1,000 行/.test(notice), notice.slice(0, 60));

const failed = checks.filter((entry) => !entry.ok);
console.log(`\n${checks.length - failed.length}/${checks.length} first-run checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
