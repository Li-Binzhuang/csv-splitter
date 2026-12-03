// Pixel acceptance for the states that CSS assertions cannot see: the focus ring, the
// frozen-column divider and the overflow arrows are all "is the right pixel lit" questions.
//
//   node frontend/scripts/check_visual_e2e.mjs            # compare with the baselines
//   node frontend/scripts/check_visual_e2e.mjs --update   # rewrite the baselines
//
// Comparison happens inside Chrome: both PNGs are drawn onto canvases and the pixels are
// counted, so this needs no image library in Node. Baselines live in
// `frontend/scripts/visual-baselines.json` together with the Chrome version and platform
// that produced them; on a different machine or Chrome the check is skipped rather than
// failed, because font rasterisation is not portable.
const FRONTEND = process.env.CSVX_VISUAL_FRONTEND ?? "http://127.0.0.1:4173/";
const API = process.env.CSVX_VISUAL_API ?? "http://127.0.0.1:8765";
const CDP = process.env.CSVX_VISUAL_CDP ?? "http://127.0.0.1:9333";

const { preflight } = await import("./lib/preflight.mjs");
await preflight({ name: "check_visual_e2e", api: API, cdp: CDP, dist: true, apiEnv: "CSVX_VISUAL_API" });
const { judgeVisual } = await import("./lib/visualjudge.mjs");
const BASELINES = new URL("./visual-baselines.json", import.meta.url);
// The pixels depend on the data, so the check owns its sheet instead of borrowing one:
// a baseline taken over "whatever t.csv happened to hold" breaks the moment the fixture
// changes, and a broken baseline says nothing about the CSS.
const ROOT = process.env.CSVX_VISUAL_ROOT ?? "/tmp/csvx-visual";
const SHEET = "visual-fixture.csv";
const UPDATE = process.argv.includes("--update");
// A thin focus ring is ~440 pixels out of 114,400 (0.38%); the noise floor here is 0, so
// the budget is deliberately tight — 0.1% still tolerates a stray antialiased edge.
const TOLERANCE = Number(process.env.CSVX_VISUAL_TOLERANCE ?? "0.001");

const fs = await import("node:fs/promises");
const { rendererDrift, rendererDriftText } = await import("./lib/visualrender.mjs");
const { VISUAL_STATES } = await import("./check_visual_baseline.mjs");
const crypto = await import("node:crypto");

/** A fixed table: changing it changes every pixel, so it is content the check owns. */
const FIXTURE = [
  "id,city,amount,qty",
  "1,CDMX,500,3",
  "2,Puebla,1000,1",
  "3,Tijuana,250,7",
  "4,CDMX,900,2",
  "5,Puebla,100,5",
  "6,Tijuana,750,4",
  "7,CDMX,125,9",
  "8,Puebla,880,6",
].join("\n") + "\n";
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
    await sleep(120);
  }
  throw new Error(`timeout waiting for ${label}`);
}

const assertions = [];
function check(name, ok, detail = "") {
  assertions.push({ name, ok });
  console.log(`${ok ? "PASS" : "FAIL"} ${name}${detail ? ` — ${detail}` : ""}`);
}

// Write the sheet where the serve root expects it before anything is captured.
await fs.mkdir(ROOT, { recursive: true }).catch(() => {});
await fs.writeFile(`${ROOT}/${SHEET}`, FIXTURE).catch((error) => {
  throw new Error(`cannot write the fixture into ${ROOT} (point CSVX_VISUAL_ROOT at a csvx serve root): ${error}`);
});
const sheetHash = crypto.createHash("sha256").update(FIXTURE).digest("hex").slice(0, 16);
console.log(`visual: fixture ${SHEET} sha=${sheetHash} root=${ROOT}`);

// What was on screen is a *build*, not just a stylesheet: record which one, so a baseline
// that no longer describes the current bundle can say so instead of looking authoritative.
async function buildStamp() {
  const assets = new URL("../dist/assets/", import.meta.url);
  const names = await fs.readdir(assets).catch(() => []);
  const pick = (extension) => names.filter((name) => name.endsWith(extension)).sort().join(",") || "none";
  const digest = async (extension) => {
    const name = pick(extension);
    if (name === "none") return "none";
    const bytes = await fs.readFile(new URL(name, assets));
    return crypto.createHash("sha256").update(bytes).digest("hex").slice(0, 16);
  };
  let commit = "no-git";
  try {
    const { execFileSync } = await import("node:child_process");
    commit = execFileSync("git", ["rev-parse", "--short", "HEAD"], { encoding: "utf8" }).trim();
  } catch {
    // not a git checkout: the hashes below still identify the bundle
  }
  return { commit, css: await digest(".css"), js: await digest(".js") };
}

const build = await buildStamp();
console.log(`visual: build ${build.commit} css=${build.css} js=${build.js}`);

const version = await send("Browser.getVersion");
const stamp = {
  chrome: version.product,
  platform: process.platform,
  // The gate launches Chrome with its own flags; record them, because two Chromes with the
  // same version and platform rasterise differently when the flags differ.
  flags: process.env.CSVX_VISUAL_FLAGS ?? "",
};
console.log(`visual: ${stamp.chrome} on ${stamp.platform}${stamp.flags ? ` [${stamp.flags}]` : ""}`);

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

/** Draw two PNG data URLs onto canvases and count differing pixels. */
const DIFF_SCRIPT = `
async ([a, b]) => {
  const load = (src) => new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error('decode failed'));
    image.src = src;
  });
  const [left, right] = await Promise.all([load(a), load(b)]);
  if (left.width !== right.width || left.height !== right.height) {
    return { width: left.width, height: right.height, differing: -1, total: 0 };
  }
  const paint = (image) => {
    const canvas = document.createElement('canvas');
    canvas.width = image.width;
    canvas.height = image.height;
    const context = canvas.getContext('2d');
    context.drawImage(image, 0, 0);
    return context.getImageData(0, 0, image.width, image.height).data;
  };
  const one = paint(left);
  const two = paint(right);
  let differing = 0;
  for (let i = 0; i < one.length; i += 4) {
    if (one[i] !== two[i] || one[i + 1] !== two[i + 1] || one[i + 2] !== two[i + 2]) {
      differing += 1;
    }
  }
  return { width: left.width, height: left.height, differing, total: one.length / 4 };
}`;

/**
 * `CSVX_VISUAL_MUTATE` injects a CSS rule before capture. It exists to prove the check
 * actually bites: a comparison that always passes is worse than none.
 */
async function applyMutation() {
  const css = process.env.CSVX_VISUAL_MUTATE;
  if (!css) return;
  await evaluate(`(() => {
    const style = document.createElement('style');
    style.textContent = ${JSON.stringify(css)};
    document.head.appendChild(style);
    return true;
  })()`);
  await sleep(250);
}

/** Pin the state so the pixels describe the same thing every run. */
const expectedFirstColumn = FIXTURE.split("\n")[0].split(",")[0].trim();

async function openSheet(sheet) {
  await send("Page.navigate", { url: FRONTEND });
  await sleep(1500);
  await waitFor("Boolean(document.querySelector('.settings-button'))", "shell");
  await evaluate(`(() => {
    // The app keeps its server base in storage; without it a static build talks to the
    // default port and shows no sheets at all.
    localStorage.setItem('csvx.apiBase', ${JSON.stringify(API)});
    localStorage.removeItem('csvx.view.v1');
    localStorage.removeItem('csvx.locked.v1');
    return true;
  })()`);
  await send("Page.navigate", { url: FRONTEND });
  await sleep(1500);
  await evaluate(`(() => { document.querySelector('.settings-button').click(); return true; })()`);
  await sleep(250);
  await evaluate(`(() => {
    const row = [...document.querySelectorAll('.settings-panel .settings-row')]
      .find((node) => node.textContent.includes('打开表格'));
    const select = row.querySelector('select');
    const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set;
    setter.call(select, ${JSON.stringify(sheet)});
    select.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  })()`);
  await sleep(1500);
  await evaluate(`(() => { if (document.querySelector('.settings-panel')) document.querySelector('.settings-button').click(); return true; })()`);
  await waitFor("Boolean(document.querySelector('.grid-wrap.virtual table.grid'))", "grid");
  // Prove the sheet we are looking at is the fixture. Setting the <select> is silent when
  // the option is missing (wrong serve root, app already on another sheet), and the run
  // then compares two different tables while reporting a pixel ratio — which is exactly
  // how a stale baseline can look authoritative for months.
  const firstColumn = await evaluate(
    `document.querySelector('.grid thead th[data-column]')?.getAttribute('data-column') ?? null`,
  );
  if (firstColumn !== expectedFirstColumn) {
    throw new Error(
      `the grid is showing ${JSON.stringify(firstColumn)}, not the fixture (expected ${JSON.stringify(expectedFirstColumn)}); ` +
        `check that ${ROOT} is the serve root and that ${sheet} exists there`,
    );
  }
  await evaluate(`(() => { document.activeElement?.blur?.(); return true; })()`);
  await sleep(400);
}

/** Where the interesting pixels are: the top-left block of the grid. */
async function gridClip() {
  const box = await evaluate(`(() => {
    const shell = document.querySelector('.grid-shell') ?? document.querySelector('.grid-wrap');
    const rect = shell.getBoundingClientRect();
    return { x: Math.round(rect.x), y: Math.round(rect.y), width: 520, height: 220 };
  })()`);
  return { ...box, scale: 1 };
}

const states = [
  {
    name: "grid-with-cursor",
    prepare: async () => {
      await evaluate(`(() => {
        const cell = document.querySelectorAll('.grid tbody tr:not(.spacer)')[1].children[2];
        cell.click();
        return true;
      })()`);
      await sleep(350);
    },
  },
  {
    name: "frozen-divider",
    prepare: async () => {
      await evaluate(`(() => {
        const frozen = document.querySelector('.grid tbody tr:not(.spacer) td.frozen');
        if (frozen) frozen.click();
        return true;
      })()`);
      await sleep(350);
    },
  },
];

const previous = UPDATE
  ? {}
  : await fs
      .readFile(BASELINES, "utf8")
      .then((text) => JSON.parse(text))
      .catch(() => ({}));
if (previous.fixture && previous.fixture.sha256 !== sheetHash && !UPDATE) {
  console.log(`visual: baselines describe fixture ${previous.fixture.sha256}, this run writes ${sheetHash}`);
  console.log("visual: re-run with --update to rebase on the current fixture");
  ws.close();
  process.exit(0);
}
// The hash comparison decides *who* should act, not just that something moved: the same
// pixels can shift because the CSS changed or because the renderer drifted. The judgement
// per state comes from lib/visualjudge.mjs; here we only collect the fact.
const cssChanged = previous.build?.css ? previous.build.css !== build.css : null;
if (cssChanged && !UPDATE) {
  console.log(`visual: stylesheet changed since the baseline (${previous.build.css} → ${build.css})`);
}
const drifted = rendererDrift(previous.stamp ?? {}, stamp);
if (drifted.length > 0 && !UPDATE) {
  // Loud on purpose: a skip that looks like a pass is how a wrong baseline survives. This
  // line says nothing was measured, and names which part of the renderer differs.
  console.log(`visual: SKIPPED — ${rendererDriftText(previous.stamp, stamp, drifted)}`);
  console.log("visual: rebase through the gate script on the baseline machine, not by hand");
  ws.close();
  // Not 0: exiting 0 makes "nothing was compared" indistinguishable from "the pixels
  // matched", and a stage that cannot measure must not be reported as a stage that passed.
  process.exit(3);
}

const written = {};
const judged = {};
let compared = 0;
// The baseline checker validates the file against this list; if it and the measured
// states drift apart, one of them is checking the wrong thing.
{
  const measured = states.map((state) => state.name);
  if (measured.join(",") !== VISUAL_STATES.join(",")) {
    throw new Error(`measured states ${JSON.stringify(measured)} do not match ${JSON.stringify(VISUAL_STATES)}`);
  }
}

for (const state of states) {
  await openSheet(SHEET);
  await state.prepare();
  await applyMutation();
  const clip = await gridClip();
  const shot = await send("Page.captureScreenshot", { format: "png", clip, captureBeyondViewport: false });
  const current = `data:image/png;base64,${shot.data}`;
  if (process.env.CSVX_VISUAL_DUMP) {
    // Keep the frame: a 8% difference means nothing until somebody looks at it.
    await fs.writeFile(`${process.env.CSVX_VISUAL_DUMP}/${state.name}.png`, Buffer.from(shot.data, "base64")).catch(() => {});
  }
  const baseline = previous.states?.[state.name];
  if (!baseline || UPDATE) {
    written[state.name] = current;
    console.log(`visual: captured baseline for ${state.name}`);
    continue;
  }
  const diff = await evaluate(`(${DIFF_SCRIPT})(${JSON.stringify([baseline, current])})`);
  const ratio = diff.total > 0 && diff.differing >= 0 ? diff.differing / diff.total : 1;
  console.log(
    `visual: ${state.name} differing=${diff.differing}/${diff.total} ratio=${(ratio * 100).toFixed(2)}%`,
  );
  compared += 1;
  check(
    `${state.name} matches its baseline`,
    ratio <= TOLERANCE,
    `${(ratio * 100).toFixed(2)}% > ${(TOLERANCE * 100).toFixed(2)}%`,
  );
  // Who should update the baseline: CSS unchanged + pixels moved is drift (suspect);
  // CSS changed + pixels moved means the style really changed (look at the diff first).
  const judgement = judgeVisual({ hasBaseline: true, cssChanged, ratio, tolerance: TOLERANCE });
  judged[state.name] = judgement;
  console.log(`visual: ${state.name} verdict=${judgement.verdict} (${judgement.state})`);
  if (judgement.verdict !== "same") {
    console.log(`visual:   ${judgement.reason}`);
    console.log(`visual:   ${judgement.advice}`);
  }
}

if (UPDATE || Object.keys(written).length > 0) {
  const merged = {
    stamp,
    build,
    fixture: { sheet: SHEET, sha256: sheetHash },
    tolerance: TOLERANCE,
    states: { ...(previous.states ?? {}), ...written },
    note: "Regenerate with --update on the machine that should own the baseline.",
  };
  await fs.writeFile(BASELINES, `${JSON.stringify(merged, null, 2)}\n`);
  console.log(`visual: wrote ${Object.keys(written).length} baseline(s) to visual-baselines.json`);
}

if (compared === 0 && Object.keys(written).length === 0) {
  check("at least one state was compared", false, "no baselines and not writing any");
}

if (compared > 0 && !UPDATE) {
  const tally = { same: 0, suspect: 0, changed: 0 };
  for (const entry of Object.values(judged)) tally[entry.verdict] += 1;
  console.log(`visual: verdicts same=${tally.same} suspect=${tally.suspect} changed=${tally.changed}`);
  for (const [name, entry] of Object.entries(judged)) {
    if (entry.verdict !== "same") console.log(`visual: ${name} → ${entry.verdict}：${entry.advice}`);
  }
  if (tally.changed > 0) {
    console.log("visual: 样式变了，先看 CSS diff 再决定是否重定基线（--update）");
  } else if (tally.suspect > 0) {
    console.log("visual: CSS 未变但像素有漂移，先重跑确认可复现，再考虑 --update");
  } else if (cssChanged === true) {
    console.log("visual: 样式包变了但像素未动，基线仍然有效；如想记录新构建可 --update（可选）");
  }
}

const failed = assertions.filter((entry) => !entry.ok);
console.log(`\n${assertions.length - failed.length}/${assertions.length} visual checks passed`);
ws.close();
process.exit(failed.length === 0 ? 0 : 1);
