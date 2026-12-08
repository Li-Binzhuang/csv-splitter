#!/usr/bin/env node
// Start (and stop) the three things every browser E2E needs, in one place.
//
// The parameters used to live in four scripts and in my head: a serve rooted at
// /tmp/csvx-fl on 8808, a static host over dist on 4173, headless Chrome on 9333. Missing
// one of them cost ten minutes and produced a wall of "start what you need" text.
//
//   node scripts/e2e_stack.mjs up        # start, then print the exact env combos
//   node scripts/e2e_stack.mjs up --rows 200000   # ...and write big200k.csv first
//   node scripts/e2e_stack.mjs status    # what is already listening
//   node scripts/e2e_stack.mjs down      # stop what `up` started
import { execFileSync, spawn } from "node:child_process";
import { access, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { BIG_SHEET, csvForRows, rowsFromArgs } from "./lib/sheetfixture.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const FRONTEND = dirname(HERE);
const REPO = dirname(FRONTEND);
const STATE = "/tmp/csvx-e2e-stack.json";
const API_PORT = process.env.CSVX_E2E_API_PORT ?? "8808";
const WEB_PORT = process.env.CSVX_E2E_WEB_PORT ?? "4173";
const CDP_PORT = process.env.CSVX_E2E_CDP_PORT ?? "9333";
const ROOT = process.env.CSVX_E2E_ROOT ?? "/tmp/csvx-fl";
const SHEET = process.env.CSVX_E2E_SHEET ?? "t.csv";
const BIG_SHEET_PATH = process.env.CSVX_E2E_BIG_SHEET ?? BIG_SHEET;

const CHROME_CANDIDATES = [
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
];

/** Start time as the OS reports it: the only reliable way to tell a live pid from a reused one. */
function startedAt(pid) {
  try {
    return execFileSync("ps", ["-o", "lstart=", "-p", String(pid)], { encoding: "utf8" }).trim();
  } catch {
    return "";
  }
}

/** Which process holds a TCP port, if any. Used to spot leftovers we did not start. */
function portOwner(port) {
  try {
    const pids = execFileSync("lsof", ["-ti", `:${port}`], { encoding: "utf8" })
      .trim()
      .split("\n")
      .filter(Boolean);
    return pids.map((pid) => {
      let command = "";
      try {
        command = execFileSync("ps", ["-o", "comm=", "-p", pid], { encoding: "utf8" }).trim();
      } catch {
        command = "?";
      }
      let args = "";
      try {
        args = execFileSync("ps", ["-o", "args=", "-p", pid], { encoding: "utf8" }).trim();
      } catch {
        args = "";
      }
      return { pid, command, args };
    });
  } catch {
    return [];
  }
}

/** Would this process plausibly be one of ours? Only then is killing it defensible. */
function looksOurs(owner) {
  const text = `${owner.args} ${owner.command}`;
  if (text.includes("csvx") && text.includes("serve")) return "a csvx serve";
  if (text.includes("http.server")) return "a static host";
  if (text.includes("remote-debugging-port") || text.includes("csvx-chrome-e2e")) return "our headless Chrome";
  return "";
}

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

/**
 * `up --rows N` writes the big sheet the export-cap E2E counts, before anything else.
 *
 * Written before the "already up" short-circuit on purpose: reusing a live stack is the
 * ordinary case, and that is exactly where a missing fixture used to hide.
 */
async function bigFixture(rowCount) {
  await mkdir(ROOT, { recursive: true });
  const sheet = join(ROOT, BIG_SHEET_PATH);
  await writeFile(sheet, csvForRows(rowCount));
  return sheet;
}

async function status() {
  const rows = [
    ["serve", API_PORT, `http://127.0.0.1:${API_PORT}/health`],
    ["static", WEB_PORT, `http://127.0.0.1:${WEB_PORT}/`],
    ["chrome", CDP_PORT, `http://127.0.0.1:${CDP_PORT}/json/version`],
  ];
  const results = await Promise.all(rows.map(([, , url]) => reachable(url)));
  rows.forEach(([label, port, url], index) => {
    // The owner matters: "up" from someone else's process is exactly how orphans hide.
    const owners = results[index] ? portOwner(port) : [];
    const who = owners.length ? `  [${owners.map((owner) => `${owner.command} pid ${owner.pid}`).join(", ")}]` : "";
    console.log(`${results[index] ? "up  " : "down"} ${label} ${url}${who}`);
  });
  return results.every(Boolean);
}

async function up() {
  // The big sheet lands before any short-circuit, so a live stack also gets it.
  const rows = rowsFromArgs(process.argv.slice(3));
  const big = rows > 0 ? await bigFixture(rows) : "";
  if (big) console.log(`fixture: ${big} (${rows} rows, generated)`);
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
  const sheet = big || (await fixture());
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
        // Without --no-sandbox the renderer crash-loops and Page.enable never answers;
        // --disable-gpu keeps it from wedging on machines with no usable GPU.
        "--no-sandbox",
        "--disable-gpu",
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

  const entries = processes.map((child, index) => ({
    role: started[index],
    pid: child.pid,
    startedAt: startedAt(child.pid),
  }));
  await writeFile(
    STATE,
    `${JSON.stringify({ entries, root: ROOT, sheet }, null, 2)}\n`,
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

async function reclaimPorts() {
  // Deliberately opt-in: without the flag we never kill something we did not start, and
  // even with it the process has to look like one of ours first.
  const ports = [API_PORT, WEB_PORT, CDP_PORT];
  for (const port of ports) {
    for (const owner of portOwner(port)) {
      const verdict = looksOurs(owner);
      if (!verdict) {
        console.log(`port ${port}: pid ${owner.pid} (${owner.command}) is not ours — leaving it alone`);
        continue;
      }
      try {
        process.kill(owner.pid, "SIGTERM");
        console.log(`port ${port}: stopped ${verdict} (pid ${owner.pid})`);
      } catch {
        console.log(`port ${port}: could not stop pid ${owner.pid}`);
      }
    }
  }
}

async function down() {
  let state = { pids: [] };
  try {
    state = JSON.parse(await readFile(STATE, "utf8"));
  } catch {
    console.log("nothing recorded; nothing to stop");
    return;
  }
  for (const entry of state.entries ?? []) {
    const current = startedAt(entry.pid);
    if (!current) {
      console.log(`${entry.role} pid ${entry.pid} was already gone`);
      continue;
    }
    if (entry.startedAt && current !== entry.startedAt) {
      // Killing here would hit an unrelated program that merely got the same pid.
      console.log(
        `${entry.role} pid ${entry.pid} is a different process now (started ${current}, ours was ${entry.startedAt}) — not touching it`,
      );
      continue;
    }
    try {
      process.kill(entry.pid, "SIGTERM");
      console.log(`stopped ${entry.role} pid ${entry.pid}`);
    } catch {
      console.log(`${entry.role} pid ${entry.pid} refused to stop`);
    }
  }
  await rm(STATE, { force: true });
  await new Promise((resolve) => setTimeout(resolve, 600));
  const still = await status();
  if (still) console.log("\nsomething is still listening — check with: lsof -ti:PORT");
}

function selfTest() {
  const cases = [
    ["/repo/target/debug/csvx serve --root /tmp/x --addr 127.0.0.1:8808", "a csvx serve"],
    ["python3 -m http.server 4173", "a static host"],
    ["Google Chrome --headless=new --remote-debugging-port=9333", "our headless Chrome"],
    ["nc -l 8808", ""],
    ["postgres -D /var/db", ""],
  ];
  let failures = 0;
  for (const [args, expected] of cases) {
    const actual = looksOurs({ pid: 0, command: args.split(" ")[0], args });
    const ok = actual === expected;
    console.log(`${ok ? "PASS" : "FAIL"} ${args} → ${actual || "not ours"}`);
    failures += ok ? 0 : 1;
  }
  console.log(`e2e_stack_self_test_failures=${failures}`);
  return failures === 0 ? 0 : 1;
}

const command = process.argv[2] ?? "status";
if (command === "--self-test") process.exit(selfTest());
if (command === "up") await up();
else if (command === "down") await down();
else if (command === "reclaim") await reclaimPorts();
else if (command === "status") await status();
else {
  console.error(`usage: node scripts/e2e_stack.mjs up [--rows N]|status|down`);
  process.exit(2);
}
// A detached serve or Chrome must not keep the process alive once the work is done.
process.exit(0);
