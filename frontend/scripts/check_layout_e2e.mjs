// Headless acceptance for the three-row shell (area LT).
//
// Measures the built frontend in real Chrome at 1280×800 and 1440×900:
//   a) menu row + quick tools + formula bar ≤ 120px;
//   b) the grid keeps ≥ 70% of the viewport height;
//   c) at most 12 top-level controls (7 menus + 5 quick tools);
//   d) no flex-wrap stacking, no overlap, no horizontal scroll, no clipped button;
//   e) the tools drawer opens from 视图 → 表格工具抽屉 and the quick tools work.
//
// Prerequisites:
//   node frontend/scripts/check_layout_e2e.mjs
//   CSVX_LAYOUT_FRONTEND=http://127.0.0.1:4173/   (serve frontend/dist)
//   CSVX_LAYOUT_API=http://127.0.0.1:8765         (a running csvx serve)
//   CSVX_LAYOUT_CDP=http://127.0.0.1:9333         (chrome --headless --remote-debugging-port)
const FRONTEND = process.env.CSVX_LAYOUT_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_LAYOUT_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_LAYOUT_CDP ?? "http://127.0.0.1:9333";

const { preflight } = await import("./lib/preflight.mjs");
await preflight({ name: "check_layout_e2e", api: API, cdp: CDP });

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

const measure = () =>
  evaluate(`(() => {
    const box = (selector) => {
      const node = document.querySelector(selector);
      if (!node) return null;
      const rect = node.getBoundingClientRect();
      return { x: rect.x, y: rect.y, w: rect.width, h: rect.height, right: rect.right, bottom: rect.bottom };
    };
    const buttons = (selector) => [...document.querySelectorAll(selector)];
    const menuButtons = buttons('.menubar-row .menu > button');
    const quickButtons = buttons('.quick-tools button.quick-tool');
    const rows = ['.menubar-row', '.quick-tools', '.formula-bar'].map((selector) => {
      const node = document.querySelector(selector);
      if (!node) return null;
      const rect = node.getBoundingClientRect();
      return { selector, h: rect.height, wrap: getComputedStyle(node).flexWrap };
    });
    const headControls = [...menuButtons, ...quickButtons].map((node) => {
      const rect = node.getBoundingClientRect();
      return {
        label: (node.textContent || '').trim(),
        x: Math.round(rect.x),
        y: Math.round(rect.y),
        w: Math.round(rect.width),
        right: Math.round(rect.right),
        visible: rect.width > 0 && rect.height > 0,
      };
    });
    let overlaps = 0;
    for (let i = 0; i < headControls.length; i += 1) {
      for (let j = i + 1; j < headControls.length; j += 1) {
        const ra = headControls[i];
        const rb = headControls[j];
        const sameRow = Math.abs(ra.y - rb.y) < 4;
        if (ra.visible && rb.visible && sameRow && ra.x < rb.x + rb.w && rb.x < ra.x + ra.w) {
          overlaps += 1;
        }
      }
    }
    const grid = box('.grid-wrap.virtual');
    const workbench = box('.workbench');
    return {
      viewport: { w: window.innerWidth, h: window.innerHeight },
      rows,
      topHeight: rows.reduce((sum, row) => sum + (row ? row.h : 0), 0),
      menuCount: menuButtons.length,
      quickCount: quickButtons.length,
      topLevel: menuButtons.length + quickButtons.length,
      headControls,
      overlaps,
      grid,
      chain: ['.grid-area', '.grid-shell', '.grid-wrap.virtual', '.grid table'].map((selector) => {
        const node = document.querySelector(selector);
        if (!node) return { selector, h: null };
        const rect = node.getBoundingClientRect();
        const style = getComputedStyle(node);
        return {
          selector,
          h: Math.round(rect.height),
          flex: style.flex,
          minHeight: style.minHeight,
          display: style.display,
          maxHeight: style.maxHeight,
        };
      }),
      workbench,
      docScrollWidth: document.documentElement.scrollWidth,
      innerWidth: window.innerWidth,
      gridRatio: grid ? grid.h / window.innerHeight : 0,
      bodyOverflowX: getComputedStyle(document.body).overflowX,
      toolbarWraps: [...document.querySelectorAll('.filters, .kind-filter, .column-filters')]
        .filter((node) => getComputedStyle(node).flexWrap === 'wrap').length,
    };
  })()`);

const assertions = [];
const check = (name, ok, detail) => {
  assertions.push({ name, ok });
  console.log(`${ok ? "PASS" : "FAIL"} ${name}${detail ? ` — ${detail}` : ""}`);
};

await send("Page.enable");
await send("Runtime.enable");
// A cached CSS file would make every check here measure the previous build.
await send("Network.enable");
await send("Network.setCacheDisabled", { cacheDisabled: true });
await send("Page.navigate", { url: FRONTEND });
await sleep(1500);
await evaluate(`(() => {
  // A remembered view would add a filter status line and change the measurement.
  for (const key of Object.keys(localStorage)) if (key.startsWith('csvx.')) localStorage.removeItem(key);
  localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)});
  return true;
})()`);

for (const [width, height] of [
  [1280, 800],
  [1440, 900],
]) {
  await send("Emulation.setDeviceMetricsOverride", {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await send("Page.navigate", { url: FRONTEND });
  await sleep(900);
  await waitFor("Boolean(document.querySelector('.grid-wrap.virtual'))", `grid at ${width}x${height}`);
  await sleep(700);

  const m = await measure();
  console.log(`\n--- ${width}×${height} ---`);
  console.log(`chain: ${JSON.stringify(m.chain)}`);
  console.log(JSON.stringify(m.rows));
  console.log(`top=${m.topHeight.toFixed(1)}px grid=${m.grid ? m.grid.h.toFixed(1) : "?"}px ratio=${(m.gridRatio * 100).toFixed(1)}% menus=${m.menuCount} quick=${m.quickCount}`);

  check(`${width}×${height}: top three rows ≤ 120px`, m.topHeight <= 120, `${m.topHeight.toFixed(1)}px`);
  check(
    `${width}×${height}: grid keeps ≥ 70% of the viewport`,
    m.gridRatio >= 0.7,
    `${(m.gridRatio * 100).toFixed(1)}%`,
  );
  check(
    `${width}×${height}: ≤ 12 top-level controls`,
    m.topLevel <= 12 && m.menuCount === 7 && m.quickCount === 5,
    `menus=${m.menuCount} quick=${m.quickCount} total=${m.topLevel}`,
  );
  check(
    `${width}×${height}: no row wraps`,
    m.rows.every((row) => row && row.wrap === "nowrap" && row.h <= 40),
    m.rows.map((row) => `${row?.selector}:${row?.h.toFixed(0)}/${row?.wrap}`).join(" "),
  );
  check(`${width}×${height}: no overlapping top controls`, m.overlaps === 0, `${m.overlaps} pair(s)`);
  check(
    `${width}×${height}: no clipped top control`,
    m.headControls.every((control) => control.visible && control.right <= m.innerWidth),
    m.headControls
      .filter((control) => !control.visible || control.right > m.innerWidth)
      .map((control) => control.label)
      .join(",") || "all inside",
  );
  check(
    `${width}×${height}: no horizontal scrollbar`,
    m.docScrollWidth <= m.innerWidth + 1,
    `${m.docScrollWidth} vs ${m.innerWidth}`,
  );
}

// An active filter must not shrink the table: the summary lives in the status bar
// and the notice floats, so the grid keeps its height.
await send("Emulation.setDeviceMetricsOverride", {
  width: 1280,
  height: 800,
  deviceScaleFactor: 1,
  mobile: false,
});
await send("Page.navigate", { url: FRONTEND });
await sleep(1200);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual'))", "grid for filtered run");
await evaluate(`(() => {
  [...document.querySelectorAll('.quick-tools button.quick-tool')]
    .find((node) => node.textContent.trim() === '筛选').click();
  return true;
})()`);
await sleep(600);
await evaluate(`(() => {
  const select = document.querySelector('.dialog-backdrop select');
  if (!select) return false;
  const target = [...select.options].map((option) => option.value).find((value) => value !== '') ?? '';
  Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(select, target);
  select.dispatchEvent(new Event('change', { bubbles: true }));
  return true;
})()`);
await sleep(900);
await evaluate(`(() => {
  const box = document.querySelector('.value-item input');
  if (!box) return false;
  box.click();
  return true;
})()`);
await sleep(200);
await evaluate(`(() => {
  const button = [...document.querySelectorAll('.value-actions button')].at(-1);
  if (!button || button.disabled) return false;
  button.click();
  return true;
})()`);
await waitFor(
  `document.querySelector('.table-footer')?.textContent?.includes('筛选已生效') ?? false`,
  "filter status in the status bar",
  15000,
);
await sleep(400);
const filtered = await evaluate(`(() => {
  const grid = document.querySelector('.grid-wrap.virtual').getBoundingClientRect();
  const footer = document.querySelector('.table-footer').getBoundingClientRect();
  return {
    ratio: grid.height / innerHeight,
    footer: Math.round(footer.height),
    status: (document.querySelector('.table-footer')?.textContent ?? '').includes('筛选已生效'),
    noticeInside: (() => {
      const notice = document.querySelector('.workbench > .notice');
      if (!notice) return true;
      return getComputedStyle(notice).position === 'absolute';
    })(),
  };
})()`);
console.log(`\nfiltered 1280×800: ${JSON.stringify(filtered)}`);
check(
  "an active filter keeps the table at ≥ 70% of the viewport",
  filtered.status && filtered.ratio >= 0.7,
  `${(filtered.ratio * 100).toFixed(1)}%`,
);
check(
  "the status bar stays one line and notices float instead of pushing",
  filtered.footer <= 26 && filtered.noticeInside,
  `footer=${filtered.footer}px`,
);

// Every dropdown must fit the viewport: a long menu scrolls instead of clipping.
const menuFit = [];
for (const label of ["文件", "编辑", "视图", "数据", "插入", "格式", "帮助"]) {
  const opened = await evaluate(`(() => {
    const button = [...document.querySelectorAll('.menubar-row .menu > button')]
      .find((node) => node.textContent.trim() === ${JSON.stringify("__LABEL__")});
    if (!button) return false;
    if (document.querySelector('.menu-list')) document.querySelector('.menubar-row .menu > button').click();
    button.click();
    return true;
  })()`.replace("__LABEL__", label));
  if (!opened) continue;
  await sleep(180);
  const fit = await evaluate(`(() => {
    const list = document.querySelector('.menu-list');
    if (!list) return null;
    const rect = list.getBoundingClientRect();
    const last = list.lastElementChild;
    const lastRect = last ? last.getBoundingClientRect() : null;
    // A rect is not proof of paint: hit-test the middle of the panel, because a
    // parent with overflow:hidden reports a rect while clipping every pixel.
    const midX = rect.left + rect.width / 2;
    const midY = rect.top + Math.min(rect.height / 2, 120);
    const hit = document.elementFromPoint(midX, midY);
    return {
      sections: list.querySelectorAll('.menu-section-label').length,
      items: list.querySelectorAll('.menu-item').length,
      inside: rect.right <= window.innerWidth + 1 && rect.bottom <= window.innerHeight + 1 && rect.left >= 0,
      scrolls: list.scrollHeight > list.clientHeight + 1,
      lastInside: lastRect ? lastRect.bottom <= window.innerHeight + 1 : true,
      painted: Boolean(hit && list.contains(hit)),
    };
  })()`);
  if (fit) menuFit.push({ label, ...fit });
  await evaluate(`(() => { document.querySelector('.menubar-row .menu > button').click(); return true; })()`);
  await sleep(120);
}
console.log(`\nmenus: ${JSON.stringify(menuFit)}`);
check(
  "every dropdown fits the viewport (scrolls instead of clipping)",
  menuFit.length === 7 &&
    menuFit.every((menu) => menu.inside && (menu.lastInside || menu.scrolls) && menu.painted),
  menuFit
    .map((menu) => `${menu.label}:${menu.items}项/${menu.sections}区/${menu.painted ? "可见" : "被裁切"}`)
    .join(" "),
);

// The table chrome moved into a drawer: open it from 视图 → 表格工具抽屉.
await send("Emulation.setDeviceMetricsOverride", {
  width: 1440,
  height: 900,
  deviceScaleFactor: 1,
  mobile: false,
});
await send("Page.navigate", { url: FRONTEND });
await sleep(1200);
await waitFor("Boolean(document.querySelector('.grid-wrap.virtual'))", "grid before drawer");
await evaluate(`(() => {
  const menus = [...document.querySelectorAll('.menubar-row .menu > button')];
  const view = menus.find((node) => node.textContent.trim() === '视图');
  view.click();
  return true;
})()`);
await sleep(200);
await evaluate(`(() => {
  const items = [...document.querySelectorAll('.menu-list .menu-item')];
  const tools = items.find((node) => node.textContent.includes('表格工具抽屉'));
  tools.click();
  return true;
})()`);
await sleep(700);
const drawer = await evaluate(`(() => {
  const aside = document.querySelector('.tools-drawer');
  if (!aside) return { open: false };
  const rect = aside.getBoundingClientRect();
  return {
    open: true,
    width: Math.round(rect.width),
    sections: aside.querySelectorAll('section').length,
    buttons: aside.querySelectorAll('button').length,
    insideViewport: rect.right <= window.innerWidth + 1 && rect.left >= 0,
  };
})()`);
console.log(`\ntools drawer: ${JSON.stringify(drawer)}`);
check(
  "the tools drawer opens from 视图 and holds the old toolbar",
  drawer.open && drawer.buttons > 20 && drawer.insideViewport,
  `buttons=${drawer.buttons} sections=${drawer.sections}`,
);

// A quick tool still runs the command the old toolbar used to expose.
await evaluate(`(() => {
  const close = document.querySelector('.tools-drawer .link-button');
  if (close) close.click();
  return true;
})()`);
await sleep(300);
await evaluate(`(() => {
  const quick = [...document.querySelectorAll('.quick-tools button.quick-tool')];
  const filter = quick.find((node) => node.textContent.trim() === '筛选');
  filter.click();
  return true;
})()`);
await sleep(600);
const dialog = await evaluate(`(() => {
  const dialog = document.querySelector('.dialog-backdrop');
  return { open: Boolean(dialog), text: dialog ? dialog.textContent.slice(0, 40) : null };
})()`);
console.log(`quick 筛选 → ${JSON.stringify(dialog)}`);
check("the 筛选 quick tool opens the filter builder", dialog.open, dialog.text ?? "no dialog");

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
