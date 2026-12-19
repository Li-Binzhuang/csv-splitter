// Headless acceptance for the focus probe vs a live draft (area A4).
//
// The probe asks /sheet for the stamp when the window gets focus, and on a change shows
// 「这张表在你不在的时候被别处改过了」. It must never touch the cell editor: no reload,
// no focus move, no value reset. Nobody had simulated "edit a cell, change the file
// elsewhere, come back" — this script does, and reads the input afterwards.
//
// Prerequisites:
//   node frontend/scripts/e2e_stack.mjs up
//   CSVX_DRAFT_FRONTEND=http://127.0.0.1:4173/
//   CSVX_DRAFT_API=http://127.0.0.1:8808
//   CSVX_DRAFT_FILE=/tmp/csvx-fl/t.csv      (the sheet the serve root reads)
//   CSVX_DRAFT_CDP=http://127.0.0.1:9333
import { readFile, writeFile } from "node:fs/promises";

const FRONTEND = process.env.CSVX_DRAFT_FRONTEND ?? "http://127.0.0.1:4173/";
const CDP = process.env.CSVX_DRAFT_CDP ?? "http://127.0.0.1:9333";
const FILE = process.env.CSVX_DRAFT_FILE ?? "/tmp/csvx-fl/t.csv";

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
  ws.send(JSON.stringify({ id, method, params }));
  return new Promise((resolve, reject) => pending.set(id, { resolve, reject }));
}
async function evaluate(expression) {
  const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
  return result.result.value;
}
async function waitFor(expression, label, timeoutMs = 15000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (await evaluate(expression)) return true;
    await sleep(150);
  }
  throw new Error(`timeout waiting for ${label}`);
}

const original = await readFile(FILE, "utf8");
const API = process.env.CSVX_DRAFT_API ?? "http://127.0.0.1:8808";
async function openEditor() {
  await send("Page.navigate", { url: `${FRONTEND}${FRONTEND.includes("?") ? "&" : "?"}v=${Date.now()}` });
  await send("Page.bringToFront");
  await waitFor("Boolean(document.querySelector('#cell-r0-c0'))", "the first cell");
  await evaluate(`document.querySelector('#cell-r0-c0').dispatchEvent(
    new MouseEvent('dblclick', { bubbles: true, cancelable: true, view: window }))`);
  await waitFor("Boolean(document.querySelector('.grid-wrap input'))", "the cell editor");
}
async function typeIntoDraft(text) {
  // 编辑框打开时带着原值（paris）；先全选再输入，才是在测「用户打的字」而不是在原值后面追加。
  await evaluate("document.querySelector('.grid-wrap input')?.select()");
  await send("Input.insertText", { text });
  await sleep(200);
  return evaluate(`(() => {
    const input = document.querySelector('.grid-wrap input');
    return { value: input.value, caret: input.selectionStart, same: document.activeElement === input };
  })()`);
}

await send("Page.enable");
await send("Runtime.enable");
await send("Network.enable");
await send("Network.setCacheDisabled", { cacheDisabled: true });
await send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 950, deviceScaleFactor: 1, mobile: false });

// Phase A — someone rewrites the base file on disk. The probe's stamp is journal-only, so
// this is the honest check of what it does (and does not) notice, beside the no-interrupt rule.
await openEditor();
const firstDraft = await typeIntoDraft("typing");
check("the editor takes the focus when it opens", firstDraft.same);
check("the draft holds the typed text", firstDraft.value === "typing", JSON.stringify(firstDraft));
await writeFile(FILE, `${original.trimEnd()}\ncsvx-other-editor,777\n`, "utf8");
await sleep(5200);
await evaluate("window.dispatchEvent(new Event('focus'))");
await sleep(700);
const baseBanner = await evaluate("Boolean(document.querySelector('.changed-elsewhere'))");
const baseText = await evaluate("document.querySelector('.changed-elsewhere')?.innerText ?? ''");
check(
  "a base-file rewrite raises the source banner",
  baseBanner === true && /底稿/.test(baseText),
  JSON.stringify({ baseBanner, baseText }),
);
const afterBase = await evaluate(`(() => {
  const input = document.querySelector('.grid-wrap input');
  return input ? { value: input.value, same: document.activeElement === input } : { gone: true };
})()`);
check("a probe does not steal the focus (base-file change)", afterBase.same === true, JSON.stringify(afterBase));
check("a probe does not reset the draft (base-file change)", afterBase.value === "typing", JSON.stringify(afterBase));
await send("Input.insertText", { text: "more" });
check("typing continues after the probe (base-file change)", (await evaluate("document.querySelector('.grid-wrap input')?.value ?? ''")) === "typingmore");
await evaluate("[...document.querySelectorAll('.changed-elsewhere button')].find((b) => b.innerText === '先不管')?.click()");

// Phase B — another editor stages an edit, which does move the journal stamp: the banner the
// probe was built for must appear without touching the draft.
await writeFile(FILE, original, "utf8");
await openEditor();
const secondDraft = await typeIntoDraft("typing");
check("the editor takes the focus when it opens (journal phase)", secondDraft.same);
const edit = await fetch(`${API}/edit?path=t.csv&action=set&row=1&col=city&value=EXTERNAL`, { method: "POST" });
check("the outside edit lands", edit.ok, String(edit.status));
// Make the base change unambiguous before the focus: this phase is about **both** causes.
await writeFile(FILE, `${original.trimEnd()}\ncsvx-both,888`, "utf8");
await sleep(5200);
await evaluate("window.dispatchEvent(new Event('focus'))");
let banner = false;
for (let attempt = 0; attempt < 30; attempt += 1) {
  banner = await evaluate("Boolean(document.querySelector('.changed-elsewhere'))");
  if (banner) break;
  await sleep(150);
}
check("the probe notices a staged edit from elsewhere", banner);
if (banner) {
  const bothText = await evaluate("document.querySelector('.changed-elsewhere')?.innerText ?? ''");
  check(
    "both causes are named when the base and the journal changed",
    /底稿/.test(bothText) && /编辑记录/.test(bothText),
    JSON.stringify(bothText),
  );
}
const afterJournal = await evaluate(`(() => {
  const input = document.querySelector('.grid-wrap input');
  return input ? { value: input.value, same: document.activeElement === input } : { gone: true };
})()`);
check("a journal-change banner does not steal the focus", afterJournal.same === true, JSON.stringify(afterJournal));
check("a journal-change banner does not reset the draft", afterJournal.value === "typing", JSON.stringify(afterJournal));
await send("Input.insertText", { text: "more" });
check("typing continues after the banner (journal change)", (await evaluate("document.querySelector('.grid-wrap input')?.value ?? ''")) === "typingmore");

await writeFile(FILE, original, "utf8");
await fetch(`${API}/journal-discard?path=t.csv`, { method: "POST" }).catch(() => {});
ws.close();

const failed = assertions.filter((entry) => !entry.ok);
console.log(`${failed.length === 0 ? "draft-focus-e2e=ok" : "draft-focus-e2e=failed"} ${assertions.length - failed.length}/${assertions.length}`);
if (failed.length > 0) process.exitCode = 1;
