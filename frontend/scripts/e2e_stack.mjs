#!/usr/bin/env node
// Start (and stop) the three things every browser E2E needs, in one place.
//
// The parameters used to live in four scripts and in my head: a serve rooted at
// /tmp/csvx-fl on 8808, a static host over dist on 4173, headless Chrome on 9333. Missing
// one of them cost ten minutes and produced a wall of "start what you need" text.
//
//   node scripts/e2e_stack.mjs up        # start, then print the exact env combos
//   node scripts/e2e_stack.mjs status    # what is already listening
//   node scripts/e2e_stack.mjs down      # stop what `up` started
import { spawn } from "node:child_process";
import { access, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const FRONTEND = dirname(HERE);
const REPO = dirname(FRONTEND);
const STATE = "/tmp/csvx-e2e-stack.json";
const API_PORT = process.env.CSVX_E2E_API_PORT ?? "8808";
const WEB_PORT = process.env.CSVX_E2E_WEB_PORT ?? "4173";
const CDP_PORT = process.env.CSVX_E2E_CDP_PORT ?? "9333";
const ROOT = process.env.CSVX_E2E_ROOT ?? "/tmp/csvx-fl";
const SHEET = process.env.CSVX_E2E_SHEET ?? "t.csv";

const CHROME_CANDIDATES = [
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
];

async function reachable(url) {
  try {
    const response = await fetch(url, { signal: AbortSignal.timeout(1500) });
    return response.ok;
  } catch {
    return false;
  }
}

async function waitFor(url, label, attempts = 60) {
  for (let attempt = 0; attempt < attempts; attempt += 1) {
    if (await reachable(url)) return true;
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  throw new Error(`${label} never answered at ${url}`);
}

function binary() {
  for (const candidate of ["target/debug/csvx", "target/release/csvx"]) {
    const path = join(REPO, candidate);
    if (existsSync(path)) return path;
  }
  throw new Error("no csvx binary: cargo build first, or set CSVX_BIN");
}

function chrome() {
  if (process.env.CSVX_E2E_CHROME) return process.env.CSVX_E2E_CHROME;
  const found = CHROME_CANDIDATES.find((path) => existsSync(path));
  if (!found) throw new Error("no Chrome/Chromium found; set CSVX_E2E_CHROME");
  return found;
}

async function fixture() {
  await mkdir(ROOT, { recursive: true });
  const sheet = join(ROOT, SHEET);
  if (!existsSync(sheet)) {
    await writeFile(sheet, "city,amount\nparis,10\nlyon,20\nnice,30\n");
  }
  return sheet;
}

async function status() {
  const rows = [
    ["serve", `http://127.0.0.1:${API_PORT}/health`],
    ["static", `http://127.0.0.1:${WEB_PORT}/`],
    ["chrome", `http://127.0.0.1:${CDP_PORT}/json/version`],
  ];
  const results = await Promise.all(rows.map(([, url]) => reachable(url)));
  rows.forEach(([label, url], index) => {
    console.log(`${results[index] ? "up  " : "down"} ${label} ${url}`);
  });
  return results.every(Boolean);
}

async function up() {
  // Serving a stale bundle is the same mistake as opening an old page: say it before the
  // E2E fails somewhere far away.
  const { distFreshness } = await import("./lib/preflight.mjs");
  const stale = await distFreshness(FRONTEND);
  if (stale) {
    console.error(`e2e stack: ${stale}`);
    process.exit(1);
  }
  if (await status()) {
    console.log("\nthe stack is already up; the env combos below work as they are");
    return printEnv();
  }
  const sheet = await fixture();
  const started = [];
  const processes = [];

  if (!(await reachable(`http://127.0.0.1:${API_PORT}/health`))) {
    const child = spawn(binary(), ["serve", "--root", ROOT, "--addr", `127.0.0.1:${API_PORT}`], {
      stdio: "ignore",
      detached: false,
    });
    processes.push(child);
    started.push("serve");
    await waitFor(`http://127.0.0.1:${API_PORT}/health`, "serve");
  }

  if (!(await reachable(`http://127.0.0.1:${WEB_PORT}/`))) {
    const child = spawn("python3", ["-m", "http.server", WEB_PORT], {
      cwd: join(FRONTEND, "dist"),
      stdio: "ignore",
    });
    processes.push(child);
    started.push("static");
    await waitFor(`http://127.0.0.1:${WEB_PORT}/`, "static host");
  }

  if (!(await reachable(`http://127.0.0.1:${CDP_PORT}/json/version`))) {
    const child = spawn(
      chrome(),
      [
        "--headless=new",
        `--remote-debugging-port=${CDP_PORT}`,
        `--user-data-dir=/tmp/csvx-chrome-e2e`,
        "--no-first-run",
        "about:blank",
      ],
      { stdio: "ignore" },
    );
    processes.push(child);
    started.push("chrome");
    await waitFor(`http://127.0.0.1:${CDP_PORT}/json/version`, "Chrome");
  }

  await writeFile(
    STATE,
    `${JSON.stringify({ pids: processes.map((child) => child.pid), started, root: ROOT, sheet }, null, 2)}\n`,
  );
  console.log(`\nstarted: ${started.join(", ") || "nothing (all were already up)"}`);
  console.log(`fixture: ${sheet} (serve root ${ROOT})`);
  return printEnv();
}

function printEnv() {
  console.log("\nenv combs for this stack:");
  console.log(`  CSVX_FE_API=http://127.0.0.1:${API_PORT} CSVX_FE_ROOT=${ROOT} npm run test:api`);
  console.log(`  CSVX_NOTICE_API=http://127.0.0.1:${API_PORT} npm run test:notice`);
  console.log(`  CSVX_OLD_API=http://127.0.0.1:${API_PORT} npm run test:oldsrv`);
  console.log(`  CSVX_VISUAL_API=http://127.0.0.1:${API_PORT} npm run test:visual`);
  console.log(`\nstop it with: node scripts/e2e_stack.mjs down`);
}

async function down() {
  let state = { pids: [] };
  try {
    state = JSON.parse(await readFile(STATE, "utf8"));
  } catch {
    console.log("nothing recorded; nothing to stop");
    return;
  }
  for (const pid of state.pids ?? []) {
    try {
      process.kill(pid, "SIGTERM");
      console.log(`stopped pid ${pid}`);
    } catch {
      console.log(`pid ${pid} was already gone`);
    }
  }
  await rm(STATE, { force: true });
  await new Promise((resolve) => setTimeout(resolve, 600));
  const still = await status();
  if (still) console.log("\nsomething is still listening — check with: lsof -ti:PORT");
}

const command = process.argv[2] ?? "status";
if (command === "up") await up();
else if (command === "down") await down();
else if (command === "status") await status();
else {
  console.error(`usage: node scripts/e2e_stack.mjs up|status|down`);
  process.exit(2);
}
// A detached serve or Chrome must not keep the process alive once the work is done.
process.exit(0);
