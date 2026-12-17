// Headless acceptance for the 「按块数拆分」 tab (UI_REACH 甲堆 #12, first slice).
//
// Three fields only: blocks, compression format, level. Runs a real `/split` job, proves the
// archive is downloadable, then re-runs it to reach the existing-output refusal and clicks
// the inline 「替换已有归档」 action. The CLI round-trip (merge + row count) is done by the
// caller after this script, because it is a shell check rather than a browser one.
//
//   CSVX_SB_FRONTEND=http://127.0.0.1:4173/ CSVX_SB_API=http://127.0.0.1:8808
//   CSVX_SB_CDP=http://127.0.0.1:9333 node frontend/scripts/check_splitblocks_e2e.mjs
const FRONTEND = process.env.CSVX_SB_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_SB_API ?? "http://127.0.0.1:8808";
const CDP = process.env.CSVX_SB_CDP ?? "http://127.0.0.1:9333";
import { fixtureSheet } from "./lib/fixture.mjs";

const SHEET = fixtureSheet("CSVX_SB");

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const assertions = [];
function check(label, ok, detail = "") {
  assertions.push({ label, ok: Boolean(ok) });
  console.log(`${ok ? "ok  " : "FAIL"} ${label}${detail ? ` — ${detail}` : ""}`);
}

async function connect() {
  for (let attempt = 0; attempt < 40; attempt += 1) {
    try {
      const page = (await (await fetch(`${CDP}/json/list`)).json()).find((item) => item.type === "page");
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
  ws.send(JSON.stringify({ id, method, params }));
  return new Promise((resolve, reject) => pending.set(id, { resolve, reject }));
}
async function evaluate(expression) {
  const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
  return result.result.value;
}
async function waitFor(expression, label, timeoutMs = 20000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (await evaluate(expression)) return true;
    await sleep(150);
  }
  throw new Error(`timeout waiting for ${label}`);
}
const clickText = (text) => `(() => {
  const b = [...document.querySelectorAll('button')].find(x => x.textContent.trim().includes(${JSON.stringify(text)}));
  b?.click();
  return b ? 1 : 0;
})()`;

const hasButton = (text) => `(() => [...document.querySelectorAll('.merge-dialog .clean-actions button')].some(b => b.textContent.trim()===${JSON.stringify(text)}))()`;

async function waitForEither(successText, replaceText, label) {
  const started = Date.now();
  // The hint sentence also contains 「替换已有…」, so text is not evidence of a refusal: only
  // the action button appearing in the dialog is. Otherwise a fresh run looks like a conflict.
  const replaceProbe = hasButton(replaceText);
  while (Date.now() - started < 30000) {
    if (await evaluate(replaceProbe)) return "conflict";
    const text = await evaluate("document.querySelector('.merge-dialog')?.innerText ?? ''");
    if (text.includes(successText)) return "success";
    await sleep(150);
  }
  throw new Error(`timeout waiting for ${label}`);
}

async function clickWhenEnabled(text) {
  for (let attempt = 0; attempt < 100; attempt += 1) {
    const state = await evaluate(`(() => {
      const b=[...document.querySelectorAll('.merge-dialog .clean-actions button')].find(x=>x.textContent.trim()===${JSON.stringify(text)});
      if (!b) return 'missing';
      if (b.disabled) return 'disabled';
      b.click();
      return 'clicked';
    })()`);
    if (state === "clicked") return;
    await sleep(150);
  }
  throw new Error(`button never became clickable: ${text}`);
}

async function submitUntilSuccess(submitText, successText, replaceText, label) {
  await evaluate(`(() => { const b=[...document.querySelectorAll('.merge-dialog .clean-actions button')].find(x=>x.textContent.trim()===${JSON.stringify(submitText)}); b?.click(); return b?1:0; })()`);
  const first = await waitForEither(successText, replaceText, label);
  if (first === "conflict") {
    // The e2e stack's root survives between gate runs; a leftover archive means the very first
    // submission meets the refusal. Replace once, then the flow continues from a clean artifact.
    await clickWhenEnabled(replaceText);
    await waitFor(`document.querySelector('.merge-dialog')?.innerText.includes(${JSON.stringify(successText)})`, label, 30000);
  }
}

await send("Page.enable");
await send("Runtime.enable");
await send("Network.enable");
await send("Network.setCacheDisabled", { cacheDisabled: true });
await send("Emulation.setDeviceMetricsOverride", { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });
await send("Page.navigate", { url: `${FRONTEND}?v=${Date.now()}` });
await sleep(600);
await evaluate(`localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)})`);
await send("Page.navigate", { url: `${FRONTEND}?v=${Date.now()}` });
await send("Page.bringToFront");
await waitFor("Boolean(document.querySelector('.grid-wrap'))", "the grid");
await evaluate(`(() => { const b=[...document.querySelectorAll('button, li, a')].find(x=>x.textContent.includes(${JSON.stringify(SHEET)})); b?.click(); return 1; })()`);
await waitFor("Boolean(document.querySelector('th[data-column]'))", "the sheet");
await evaluate(clickText("文件"));
await waitFor("Boolean(document.querySelector('.menu-list, .menubar-menu, .context-menu')) || [...document.querySelectorAll('button')].some(b => b.textContent.includes('合并 / 拆分'))", "the file menu");
await evaluate(clickText("合并 / 拆分文件"));
await waitFor("Boolean(document.querySelector('.merge-dialog'))", "the merge/split dialog");
await evaluate(clickText("按块数拆分"));
await waitFor("Boolean(document.querySelector('input[aria-label=\"拆成几块\"]'))", "the block-count field");

const levelDisabled = await evaluate("document.querySelector('input[aria-label=\"压缩级别\"]').disabled");
const reason = await evaluate("[...document.querySelectorAll('.merge-dialog .hint')].map(x=>x.textContent).find(t=>t.includes('灰着')) ?? ''");
check("level is disabled while no compression is chosen", levelDisabled === true);
check("the disabled field says why in the same place", reason.includes("灰着"), reason);
await evaluate(`(() => { const s=document.querySelector('select[aria-label="压缩格式"]'); const setter=Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype,'value').set; setter.call(s,'zst'); s.dispatchEvent(new Event('change', {bubbles:true})); return s.value; })()`);
await sleep(200);
check("choosing zstd enables level", (await evaluate("document.querySelector('input[aria-label=\"压缩级别\"]').disabled")) === false);
// React 的受控输入只认原生 setter：直接 `.value=` 会绕过它，状态仍停在默认值（1000）。
await evaluate(`(() => { const i=document.querySelector('input[aria-label="拆成几块"]'); const setter=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set; setter.call(i,'3'); i.dispatchEvent(new Event('input',{bubbles:true})); return i.value; })()`);
await evaluate(`(() => { const i=document.querySelector('input[aria-label="压缩级别"]'); const setter=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set; setter.call(i,'5'); i.dispatchEvent(new Event('input',{bubbles:true})); return i.value; })()`);
check("the block-count field holds what was typed", (await evaluate("document.querySelector('input[aria-label=\"拆成几块\"]').value")) === "3");
await submitUntilSuccess("开始按块数拆分", "已按 3 块拆分", "替换已有归档", "the first split");
check("a real split job completes from the form", true);

const archive = `${SHEET.replace(/\.[^.]+$/, "")}-split.tar`;
const download = await fetch(`${API}/download?path=${encodeURIComponent(archive)}`, { method: "HEAD" });
check("the archive is a real downloadable file", download.ok, `${archive} → ${download.status}`);

// Rerun with the same output: the archive now exists, so the route must refuse.
await clickWhenEnabled("开始按块数拆分");
await waitFor(hasButton("替换已有归档"), "the existing-archive action");
check("an existing archive is refused instead of silently replaced", true);
await clickWhenEnabled("替换已有归档");
await waitFor("document.querySelector('.merge-dialog')?.innerText.includes('已按 3 块拆分')", "the replacing split to finish");
check("the inline action replaces the archive", true);

// The inverse: the archive just produced must be selectable and merge back into a CSV,
// with the same existing-output rule and inline replace on this side too.
await evaluate(clickText("从归档拼回"));
await waitFor("Boolean(document.querySelector('select[aria-label=\"要拼回的归档\"]'))", "the archive picker");
const picked = await evaluate(`(() => { const s=document.querySelector('select[aria-label="要拼回的归档"]'); return [...s.options].map(o=>o.value); })()`);
check("the archive just created is in the picker", picked.includes(archive), picked.join(", "));
const outName = await evaluate("document.querySelector('input[aria-label=\"输出 CSV 路径\"]').value");
check("the output CSV name is derived", outName.length > 0, outName);
await waitFor("[...document.querySelectorAll('.merge-dialog .clean-actions button')].some(b => b.textContent.trim()==='从归档拼回' && !b.disabled)", "the merge button to become enabled");
await submitUntilSuccess("从归档拼回", "已拼回", "替换已有文件", "the first merge");
const mergedText = await evaluate("document.querySelector('.merge-dialog')?.innerText ?? ''");
check("merge reports chunk and record counts", /merged \d+ chunk\(s\), \d+ records/.test(mergedText), mergedText.slice(-160));
check("merge names the absolute output path", /→ \//.test(mergedText), mergedText.slice(-120));

// Second run: the CSV exists, so the route refuses and the dialog offers its inline replace.
await clickWhenEnabled("从归档拼回");
await waitFor(hasButton("替换已有文件"), "the existing-CSV action");
check("an existing CSV is refused instead of silently replaced", true);
await clickWhenEnabled("替换已有文件");
await waitFor("document.querySelector('.merge-dialog')?.innerText.includes('已拼回')", "the replacing merge to finish");
check("the inline action replaces the CSV", true);

ws.close();
const failed = assertions.filter((entry) => !entry.ok);
console.log(`${failed.length === 0 ? "splitblocks-e2e=ok" : "splitblocks-e2e=failed"} ${assertions.length - failed.length}/${assertions.length}`);
if (failed.length > 0) process.exitCode = 1;
