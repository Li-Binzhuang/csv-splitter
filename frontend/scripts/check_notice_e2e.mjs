// The notice line must survive being repeated.
//
// Showing the same sentence twice used to inherit the first countdown — React skips a
// state update when the value is unchanged, so the timer never restarted and the second
// message could vanish immediately. This drives the real UI twice, three seconds apart,
// and checks the line is still there after the first deadline would have passed.
//
//   node frontend/scripts/check_notice_e2e.mjs
//   CSVX_NOTICE_API/FRONTEND/CDP/SHEET/ROOT  (same knobs as the other harnesses)
const FRONTEND = process.env.CSVX_NOTICE_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_NOTICE_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_NOTICE_CDP ?? "http://127.0.0.1:9333";

const { preflight } = await import("./lib/preflight.mjs");
await preflight({ name: "check_notice_e2e", api: API, cdp: CDP, dist: true, apiEnv: "CSVX_NOTICE_API" });
const SHEET = fixtureSheet("NOTICE", "t.csv");

import { fixtureSheet } from "./lib/fixture.mjs";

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

const assertions = [];
function check(name, ok, detail = "") {
  assertions.push({ name, ok });
  console.log(`${ok ? "PASS" : "FAIL"} ${name}${detail ? ` — ${detail}` : ""}`);
}

await send("Page.enable");
await send("Runtime.enable");
await send("Network.enable");
await send("Network.setCacheDisabled", { cacheDisabled: true });
await send("Page.navigate", { url: FRONTEND });
// Wait for the shell rather than for a stopwatch: a fixed sleep is either too short on a loaded machine or three seconds too long here.
await waitFor("Boolean(document.querySelector('.settings-button'))", "app shell", 15000);
await evaluate(`(() => {
  localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)});
  localStorage.removeItem('csvx.view.v1');
  return true;
})()`);
await send("Page.navigate", { url: FRONTEND });
await waitFor("Boolean(document.querySelector('.settings-button'))", "app shell after reload", 15000);
await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
await waitFor("Boolean(document.querySelector('.settings-panel'))", "settings panel", 5000);
await evaluate(`(() => {
  const row = [...document.querySelectorAll('.settings-panel .settings-row')]
    .find((node) => node.textContent.includes('打开表格'));
  const select = row.querySelector('select');
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
  setter.call(select, ${JSON.stringify(SHEET)});
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await evaluate(`(() => { if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click(); return true; })()`);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "grid");

/**
 * Copying the export command is a stable, repeatable notice: the same sentence every time,
 * straight from the status bar, with no dialog in the way.
 */
async function startExportOnce() {
  await evaluate(`(() => {
    const trigger = document.querySelector('.quick-export > button');
    if (trigger) trigger.click();
    return Boolean(trigger);
  })()`);
  await sleep(250);
  await evaluate(`(() => {
    const item = [...document.querySelectorAll('.quick-export-list [role=menuitem]')]
      .find((node) => node.textContent.trim().startsWith('导出 CSV（'));
    if (item) item.click();
    return Boolean(item);
  })()`);
  await waitFor("Boolean(document.querySelector('.cell-status[title^=\"点击复制\"] .link-button'))", "export status");
}

async function copyCommandOnce() {
  await evaluate(`(() => {
    const button = document.querySelector('.cell-status[title^="点击复制"] .link-button');
    if (button) button.click();
    return Boolean(button);
  })()`);
  await sleep(150);
  return evaluate("document.querySelector('.workbench > .notice')?.textContent?.trim() ?? ''");
}

await startExportOnce();
const first = await copyCommandOnce();
console.log(`first notice: "${first}"`);
check("the copy shows a notice", first.length > 0, first || "empty");

// Wait until the first countdown is nearly over, then repeat the identical sentence.
await sleep(3300);
const second = await copyCommandOnce();
console.log(`second notice after 3.3s: "${second}"`);
check("the repeat shows the same sentence", second === first, `${second} vs ${first}`);

// The first timer would fire here (3.3s + 0.9s > 4s). The platform: it must still be up.
await sleep(900);
const stillThere = await evaluate("document.querySelector('.workbench > .notice')?.textContent?.trim() ?? ''");
console.log(`0.9s after the repeat (4.2s after the first): "${stillThere}"`);
check("the repeat restarted the countdown", stillThere === first, stillThere || "cleared");

// And it must still clear itself.
await sleep(4200);
const cleared = await evaluate("Boolean(document.querySelector('.workbench > .notice'))");
console.log(`after the second countdown: notice present = ${cleared}`);
check("the notice still clears itself", cleared === false, String(cleared));

await send("Target.closeTarget", { targetId: target.id }).catch(() => {});
const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} notice checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
