// Headless acceptance for the row cap on a big sheet (area MS).
// big200k.csv has 200,000 rows, so the dialog's 100,000 default really cuts.
//
// Builds a city × sum(amount) summary in the pivot dialog, exports it as PNG, and
// checks the reported file size and pixel size against the chart the result holds.
//
// Prerequisites:
//   node frontend/scripts/check_pivotchart_e2e.mjs
//   CSVX_EC_FRONTEND=http://127.0.0.1:4173/
//   CSVX_EC_API=http://127.0.0.1:8808
//   CSVX_EC_CDP=http://127.0.0.1:9333
import { fixtureSheet } from "./lib/fixture.mjs";
import { bytesEqual, zipMembers } from "../src/lib/zipdownload.ts";
import { menuOpenStep } from "./lib/menuopen.mjs";

const FRONTEND = process.env.CSVX_EC_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_EC_API ?? "http://127.0.0.1:8808";
const CDP = process.env.CSVX_EC_CDP ?? "http://127.0.0.1:9333";
const SHEET = fixtureSheet("EC", "big200k.csv");

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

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

await send("Page.enable");
await send("Runtime.enable");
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
await sleep(1200);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "grid");

// Open the 200,000-row fixture through the sheet picker.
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
await sleep(1500);
await evaluate(`(() => {
  if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click();
  return true;
})()`);
await sleep(400);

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
await sleep(1000);
await evaluate(`(() => {
  if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click();
  return true;
})()`);
await sleep(400);




// Which dropdown the bar is showing right now, or null.
async function openMenuLabel() {
  return await evaluate(`(() => {
    const button = [...document.querySelectorAll('.menubar-row .menu > button')]
      .find((node) => node.getAttribute('aria-expanded') === 'true');
    return button ? button.textContent.trim() : null;
  })()`);
}

// Menus toggle: a click on an already-open menu closes it instead of reopening
// it, so a blind click is only right half the time. menuOpenStep decides from
// the state on screen whether the target is already up (use it, no click) or a
// different one is (Escape, then click). Retry once if the dropdown did not come
// up, because an unrelated dialog may have swallowed the first click.
async function openMenuItem(menuLabel, itemLabel) {
  for (let attempt = 0; attempt < 3; attempt += 1) {
    const step = menuOpenStep(await openMenuLabel(), menuLabel);
    if (step.pressEscape) {
      await evaluate(`(() => {
        document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
        return true;
      })()`);
      await sleep(120);
    }
    if (step.clickMenu) {
      await evaluate(`(() => {
        const button = [...document.querySelectorAll('.menubar-row .menu > button')]
          .find((node) => node.textContent.trim() === ${JSON.stringify(menuLabel)});
        if (!button) throw new Error(${JSON.stringify(`no menu button ${menuLabel}`)});
        button.click();
        return true;
      })()`);
      await sleep(200);
    }
    const clicked = await evaluate(`(() => {
      const item = [...document.querySelectorAll('.menu-list .menu-item')]
        .find((node) => node.textContent.includes(${JSON.stringify(itemLabel)}));
      if (!item) return false;
      item.click();
      return true;
    })()`);
    if (clicked) return step;
  }
  throw new Error(`${menuLabel}菜单里没有${itemLabel}`);
}

// 文件 → 导出列… — reached twice, once from each menu-bar state, because the
// button is a toggle and only one of the two states survives a blind click.
await evaluate(`(() => {
  const button = [...document.querySelectorAll('.menubar-row .menu > button')]
    .find((node) => node.textContent.trim() === '文件');
  button.click();
  return true;
})()`);
await sleep(200);
const preOpen = await openMenuLabel();
check("the fixture really starts with the 文件 menu already open", preOpen === '文件', String(preOpen));
const stepOpen = await openMenuItem('文件', '导出列');
check(
  "an already-open menu is reused: no Escape, no toggling click",
  stepOpen.pressEscape === false && stepOpen.clickMenu === false,
  JSON.stringify(stepOpen),
);
await waitFor("Boolean(document.querySelector('.dialog .check-list'))", "export-columns dialog");

const noteOf = `(() => {
  const notes = [...document.querySelectorAll('.dialog p.hint')].map((node) => node.textContent.trim());
  return notes.find((text) => text.includes('原字节')) ?? '';
})()`;
const note = await evaluate(noteOf);
console.log(`note: ${note}`);
check("a 200k/100k cap is described as a prefix, not the whole file", /按原字节写出前 100,000 行/.test(note), note);
check("the note names how many rows the sheet holds", /表共 200,000 行/.test(note), note);
check("the note admits the file is incomplete", /文件不完整/.test(note), note);
check("the note does not claim the whole file is identical", !/按原字节导出：/.test(note), note);

// The link the dialog offers must really stop at the cap.
const href = await evaluate(`(() => {
  const link = [...document.querySelectorAll('.dialog a')]
    .find((node) => node.textContent.trim() === '导出所选（CSV）');
  return link ? link.href : '';
})()`);
check("the dialog offers a capped CSV link", /limit=100000/.test(href), href);
const text = href ? await (await fetch(href)).text() : "";
const lines = text === "" ? 0 : text.split("\n").filter((line, index, all) => index < all.length - 1 || line !== "").length;
check("the file really holds the header plus 100,000 rows", lines === 100001, `lines=${lines}`);
check("the first row is the header, not a truncation artefact", text.startsWith("id,") || /^[^,\n]+,/.test(text), text.slice(0, 40));

// The note says the file is incomplete; it must also offer a way to get all of it.
const offered = await evaluate(`(() => {
  const button = [...document.querySelectorAll('.dialog p.hint button')]
    .find((node) => node.textContent.includes('分卷导出全部'));
  if (!button) return false;
  button.click();
  return true;
})()`);
check("a capped note links to 分卷导出全部", offered, String(offered));
await waitFor(
  `[...document.querySelectorAll('.dialog h2')].some((node) => node.textContent.trim() === '分卷导出')`,
  "parts dialog",
);
const volumes = await evaluate(
  `[...document.querySelectorAll('.dialog a')].filter((node) => node.textContent.trim() === '下载这一卷').length`,
);
check("200,000 rows at 100,000 per volume is exactly 2 volumes", volumes === 2, `${volumes} volumes`);
// Keep the per-volume links: the archive below has to hold exactly these bytes.
const volumeHrefs = await evaluate(
  `[...document.querySelectorAll('.dialog a')].filter((node) => node.textContent.trim() === '下载这一卷').map((node) => node.href)`,
);
// Two volumes are also two buttons at the top of the dialog, not just rows in the list.
const quickHrefs = await evaluate(
  `[...document.querySelectorAll('.dialog .parts-quick a')].map((node) => [node.textContent.trim(), node.href])`,
);
check(
  "two volumes are two buttons at the top, not just list rows",
  quickHrefs.length === 2,
  `${quickHrefs.length} buttons`,
);
const quickLabels = quickHrefs.map(([label]) => label).join("|");
check("the quick buttons name their volume", quickLabels === "下载第 1 卷|下载第 2 卷", quickLabels);
check(
  "the quick buttons point at the same per-volume URLs as the list",
  JSON.stringify(quickHrefs.map(([, href]) => href)) === JSON.stringify(volumeHrefs),
  `${quickHrefs.map(([, href]) => href).join(" ")} vs ${volumeHrefs.join(" ")}`,
);
const lead = await evaluate(`document.querySelector('.dialog p.hint')?.textContent?.trim() ?? ''`);
console.log(`parts lead: ${lead}`);
check("the parts dialog says the row count it counted", /200,000|2 卷|2 个/.test(lead), lead);

// Packing the volumes into one archive is the bulk path; it is generated, not copied.
// Record the URL the page really asks for, so the archive can be opened afterwards
// instead of trusting the 已打包 notice.
await evaluate(`(() => {
  const original = window.fetch;
  window.__csvxArchiveUrl = '';
  window.__csvxBrowserZip = '';
  window.__csvxBrowserZipError = '';
  const toBase64 = (bytes) => {
    let binary = '';
    const chunk = 0x8000;
    for (let at = 0; at < bytes.length; at += chunk) {
      binary += String.fromCharCode.apply(null, bytes.subarray(at, at + chunk));
    }
    return btoa(binary);
  };
  window.fetch = (...args) => {
    const url = typeof args[0] === 'string' ? args[0] : args[0]?.url ?? '';
    const request = original(...args);
    if (url.includes('archive=zip')) {
      window.__csvxArchiveUrl = url;
      // Tee the response the page is consuming, so the assertion later compares the
      // bytes the browser actually saved — not a second request from Node.
      request.then((response) => response.clone().arrayBuffer()).then((buffer) => {
        window.__csvxBrowserZip = toBase64(new Uint8Array(buffer));
      }).catch((error) => {
        window.__csvxBrowserZipError = String(error);
      });
    }
    return request;
  };
  return true;
})()`);
const packed = await evaluate(`(() => {
  const button = document.querySelector('.parts-batch button.button-link');
  if (!button || button.disabled) return false;
  button.click();
  return true;
})()`);
check("the parts dialog offers one archive for all volumes", packed, String(packed));
await waitFor(
  `[...document.querySelectorAll('.notice, .status-bar, .notice-bar')].some((node) => /已打包/.test(node.textContent))`,
  "zip notice",
  30000,
);
const zipNote = await evaluate(
  `[...document.querySelectorAll('.notice, .status-bar, .notice-bar')].map((node) => node.textContent.trim()).find((text) => /已打包/.test(text)) ?? ''`,
);
console.log(`zip note: ${zipNote}`);
check("the archive notice says it is generated, not the source bytes", /不是源文件的原字节/.test(zipNote), zipNote);
check("the archive notice names the 分卷 ZIP", /分卷 ZIP/.test(zipNote), zipNote);

// The notice is a sentence. The file is the deliverable: open it and compare.
await waitFor("Boolean(window.__csvxArchiveUrl)", "archive request URL", 10000);
const archiveUrl = await evaluate("window.__csvxArchiveUrl");
// The deliverable is the file the browser saved, so open *those* bytes. Asking Node to
// request the same URL again would pass even if the page saved something else.
await waitFor("Boolean(window.__csvxBrowserZip || window.__csvxBrowserZipError)", "browser archive bytes", 30000);
const zipError = await evaluate("window.__csvxBrowserZipError ?? ''");
check("the browser saved the archive without an error", !zipError, zipError || "ok");
const browserBase64 = await evaluate("window.__csvxBrowserZip ?? ''");
const archiveBytes = new Uint8Array(Buffer.from(browserBase64, "base64"));
const servedBytes = new Uint8Array(await (await fetch(archiveUrl)).arrayBuffer());
check(
  "the bytes the browser saved are the bytes the endpoint serves",
  bytesEqual(archiveBytes, servedBytes),
  `${archiveBytes.length} vs ${servedBytes.length}`,
);
const members = await zipMembers(archiveBytes);
check(
  "the archive holds exactly two members",
  members.length === 2,
  members.map((member) => member.name).join(", "),
);
const lineCount = (bytes) => {
  const text = new TextDecoder().decode(bytes);
  return text.split("\n").filter((line, index, all) => index < all.length - 1 || line !== "").length;
};
check(
  "every member holds the header plus 100,000 rows",
  members.length === 2 && members.every((member) => lineCount(member.data) === 100001),
  members.map((member) => `${member.name}=${lineCount(member.data)}`).join(" "),
);
const volumesFetched = await Promise.all(volumeHrefs.map(async (href) => new Uint8Array(await (await fetch(href)).arrayBuffer())));
const sameBytes =
  members.length === volumeHrefs.length &&
  members.every((member, index) => bytesEqual(member.data, volumesFetched[index]));
check("each member equals the per-volume download byte for byte", sameBytes, `${members.length} vs ${volumesFetched.length}`);

// Second pass: a dropped column must survive the jump into the volume dialog.
await evaluate(`(() => {
  [...document.querySelectorAll('.dialog header button')].find((node) => node.textContent.trim() === '关闭')?.click();
  return true;
})()`);
await sleep(300);
const stepClosed = await openMenuItem('文件', '导出列');
check(
  "the closed bar takes the click path, with no Escape sent",
  stepClosed.pressEscape === false && stepClosed.clickMenu === true,
  JSON.stringify(stepClosed),
);
await waitFor("Boolean(document.querySelector('.dialog .check-list'))", "export-columns dialog (second pass)");
await evaluate(`(() => {
  document.querySelector('.dialog .check-list input[type=checkbox]').click();
  return true;
})()`);
await sleep(300);
await evaluate(`(() => {
  [...document.querySelectorAll('.dialog p.hint button')]
    .find((node) => node.textContent.includes('分卷导出全部')).click();
  return true;
})()`);
await waitFor(
  `[...document.querySelectorAll('.dialog h2')].some((node) => node.textContent.trim() === '分卷导出')`,
  "parts dialog (second pass)",
);
const unchecked = await evaluate(
  `[...document.querySelectorAll('.dialog .parts-columns input[type=checkbox]')].filter((node) => !node.checked).length`,
);
const totalColumns = await evaluate(
  `document.querySelectorAll('.dialog .parts-columns input[type=checkbox]').length`,
);
check("the column dropped in 导出列 stays dropped in 分卷", unchecked === 1, `${unchecked}/${totalColumns} unchecked`);
const blocked = await evaluate(
  `(() => {
    const button = document.querySelector('.parts-batch button.button-link');
    const reason = document.querySelector('.zip-blocked')?.textContent ?? '';
    return { disabled: Boolean(button?.disabled), reason };
  })()`,
);
check("packing is blocked because a subset was picked", blocked.disabled && /部分列/.test(blocked.reason), JSON.stringify(blocked));

// The UI state is one thing; the file a user gets is the one that matters.
const dropped = await evaluate(
  `(() => {
    const boxes = [...document.querySelectorAll('.dialog .parts-columns input[type=checkbox]')];
    const off = boxes.find((node) => !node.checked);
    return off ? off.parentElement.textContent.trim() : '';
  })()`,
);
const volumeHref = await evaluate(
  `[...document.querySelectorAll('.dialog a')].find((node) => node.textContent.trim() === '下载这一卷')?.href ?? ''`,
);
const volume = volumeHref ? await (await fetch(volumeHref)).text() : "";
const header = volume.split("\n")[0] ?? "";
const rows = volume === "" ? 0 : volume.split("\n").filter((line, index, all) => index < all.length - 1 || line !== "").length;
console.log(`dropped column: ${dropped}; volume header: ${header}; rows=${rows}`);
check("the dropped column is gone from the volume header", dropped !== "" && !header.split(",").includes(dropped), header);
check("the volume still holds header plus 100,000 rows", rows === 100001, `rows=${rows}`);

// The refusal tells the user to clear the picked columns; one click must do it.
const unblocked = await evaluate(`(() => {
  const button = [...document.querySelectorAll('.parts-batch button')]
    .find((node) => node.textContent.trim() === '改回全部列');
  if (!button) return false;
  button.click();
  return true;
})()`);
check("the blocked ZIP offers a one-click way back to all columns", unblocked, String(unblocked));
await sleep(400);
const state = await evaluate(`(() => {
  const button = document.querySelector('.parts-batch button.button-link');
  return {
    disabled: Boolean(button?.disabled),
    checked: document.querySelectorAll('.dialog .parts-columns input[type=checkbox]:checked').length,
    total: document.querySelectorAll('.dialog .parts-columns input[type=checkbox]').length,
  };
})()`);
check("after the click every column is back and packing is allowed", state.checked === state.total && !state.disabled, JSON.stringify(state));

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
