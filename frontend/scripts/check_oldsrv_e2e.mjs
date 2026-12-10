// The compatibility path: a serve too old to send `rowIds`.
//
// The grid refuses to edit an unmapped view — correct — but it used to refuse without
// offering a way out. This checks the refusal *and* the button that clears the view.
//
// It runs in its own Chrome target so the interception below cannot leak into any other
// script's page: rewriting `/rows` responses in a shared tab broke the next steps the
// first time this was tried.
//
//   node frontend/scripts/check_oldsrv_e2e.mjs
//   CSVX_OLD_API=http://127.0.0.1:8811 CSVX_OLD_FRONTEND=http://127.0.0.1:4173/ CSVX_OLD_CDP=http://127.0.0.1:9333
const FRONTEND = process.env.CSVX_OLD_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_OLD_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_OLD_CDP ?? "http://127.0.0.1:9333";

const { preflight } = await import("./lib/preflight.mjs");
await preflight({ name: "check_oldsrv_e2e", api: API, cdp: CDP, dist: true, apiEnv: "CSVX_OLD_API" });
const SHEET = fixtureSheet("OLD", "t.csv");

import { fixtureSheet } from "./lib/fixture.mjs";

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** A fresh tab, so the response rewriting stays inside this check. */
async function openTarget() {
  for (let attempt = 0; attempt < 40; attempt += 1) {
    try {
      const created = await fetch(`${CDP}/json/new?${encodeURIComponent("about:blank")}`, { method: "PUT" });
      if (created.ok) return await created.json();
      const fallback = await fetch(`${CDP}/json/new?${encodeURIComponent("about:blank")}`);
      if (fallback.ok) return await fallback.json();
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
function check(name, ok, detail = "") {
  assertions.push({ name, ok });
  console.log(`${ok ? "PASS" : "FAIL"} ${name}${detail ? ` — ${detail}` : ""}`);
}

await send("Page.enable");
await send("Runtime.enable");
await send("Network.enable");
await send("Network.setCacheDisabled", { cacheDisabled: true });
await send("Emulation.setDeviceMetricsOverride", {
  width: 1280,
  height: 800,
  deviceScaleFactor: 1,
  mobile: false,
});

// An old serve: same JSON, minus the field this check is about.
let rewrites = 0;
ws.addEventListener("message", async (event) => {
  const message = JSON.parse(event.data);
  if (message.method !== "Fetch.requestPaused") return;
  const { requestId, responseStatusCode, responseHeaders } = message.params;
  try {
    const body = await send("Fetch.getResponseBody", { requestId });
    const text = body.base64Encoded ? Buffer.from(body.body, "base64").toString("utf8") : body.body;
    const stripped = text.replace(/,"rowIds":\[[^\]]*\]/g, "");
    if (stripped !== text) rewrites += 1;
    await send("Fetch.fulfillRequest", {
      requestId,
      responseCode: responseStatusCode ?? 200,
      responseHeaders: responseHeaders ?? [],
      body: Buffer.from(stripped, "utf8").toString("base64"),
    });
  } catch {
    await send("Fetch.continueRequest", { requestId }).catch(() => {});
  }
});
await send("Fetch.enable", { patterns: [{ urlPattern: "*/rows*", requestStage: "Response" }] });

await send("Page.navigate", { url: FRONTEND });
await sleep(1600);
await evaluate(`(() => {
  localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)});
  const views = JSON.parse(localStorage.getItem('csvx.view.v1') ?? '{}');
  views[${JSON.stringify(SHEET)}] = { where: 'city=CDMX', order: '' };
  localStorage.setItem('csvx.view.v1', JSON.stringify(views));
  return true;
})()`);
await send("Page.navigate", { url: FRONTEND });
await sleep(1800);
await waitFor("Boolean(document.querySelector('.settings-button'))", "shell");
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
await sleep(1800);
await evaluate(`(() => { if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click(); return true; })()`);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "grid");
console.log(`old serve: stripped rowIds from ${rewrites} response(s)`);
check("the page was served without row ids", rewrites > 0, `${rewrites} response(s)`);

await evaluate(`(() => {
  const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[1];
  cell.click();
  cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  return true;
})()`);
await sleep(500);
const refusal = await evaluate(`(() => {
  const notice = document.querySelector('.workbench > .notice');
  const button = notice?.querySelector('.notice-action');
  return {
    editor: document.querySelectorAll('.grid tbody input').length,
    notice: notice?.textContent?.trim() ?? '',
    label: button?.textContent?.trim() ?? '',
  };
})()`);
const diag = await evaluate(`(() => ({
  rows: document.querySelectorAll('.grid tbody tr:not(.spacer)').length,
  first: [...(document.querySelectorAll('.grid tbody tr:not(.spacer)')[0]?.children ?? [])].map((c) => c.textContent.trim()).slice(0, 3),
  notices: [...document.querySelectorAll('.notice')].map((n) => n.textContent.trim().slice(0, 40)),
  state: document.querySelector('.error')?.textContent?.trim() ?? '',
}))()`);
console.log(`diag: ${JSON.stringify(diag)}`);
console.log(`refusal: editor=${refusal.editor} label="${refusal.label}" notice="${refusal.notice.slice(0, 40)}…"`);
check("an unmapped view refuses the edit", refusal.editor === 0, String(refusal.editor));
check("the refusal names the view", /筛选/.test(refusal.notice), refusal.notice);
check("the refusal offers the button", refusal.label === "清除筛选并排序", refusal.label || "no button");

if (refusal.label) {
  await evaluate(`(() => {
    document.querySelector('.workbench > .notice .notice-action').click();
    return true;
  })()`);
  await sleep(1600);
  const after = await evaluate(`(() => ({
    notice: document.querySelector('.workbench > .notice')?.textContent?.trim() ?? '',
    where: JSON.parse(localStorage.getItem('csvx.view.v1') ?? '{}')[${JSON.stringify(SHEET)}]?.where ?? '<none>',
    rows: document.querySelectorAll('.grid tbody tr:not(.spacer)').length,
  }))()`);
  console.log(`after the button: where=${JSON.stringify(after.where)} notice="${after.notice}" rows=${after.rows}`);
  check(
    "the button clears the blocking view",
    after.where === "" || after.where === "<none>",
    after.where,
  );
  // The real property: the cleared view stays cleared after a reload. A stored filter
  // that survives would quietly bring the refusal back on the next visit.
  await send("Page.reload", {});
  await sleep(2200);
  await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "grid after reload");
  const reloaded = await evaluate(`(() => ({
    rows: document.querySelectorAll('.grid tbody tr:not(.spacer)').length,
    where: JSON.parse(localStorage.getItem('csvx.view.v1') ?? '{}')[${JSON.stringify(SHEET)}]?.where ?? '<none>',
  }))()`);
  console.log(`after reload: where=${JSON.stringify(reloaded.where)} rows=${reloaded.rows}`);
  check("the cleared view does not come back after a reload", reloaded.rows > 24, `${reloaded.rows} rows`);
  // With no filter the row is its own file row again, so the editor must open.
  await evaluate(`(() => {
    const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[0].children[1];
    cell.click();
    cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
    return true;
  })()`);
  await sleep(600);
  const editable = await evaluate("document.querySelectorAll('.grid tbody input').length");
  console.log(`after the button: editors=${editable}`);
  check("the edit works once the view is cleared", editable === 1, String(editable));
}

await send("Fetch.disable");
await send("Target.closeTarget", { targetId: target.id }).catch(() => {});

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} old-serve checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
