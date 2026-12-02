// Fail fast when the harness points at the wrong place.
//
// Twice now a run spent its first minutes in `timeout waiting for …` because the serve was
// rooted somewhere other than where the script copies its fixture, or because nothing was
// listening at all. A ten-second check that names the URL and the expected file turns that
// into one line you can act on.
import { access, readdir, stat } from "node:fs/promises";
import { join } from "node:path";

import { loadEndpoints, unadvertised } from "./endpoints.mjs";

/**
 * `frontend/dist` older than `frontend/src` means the page under test is not the code in
 * the editor: a stale bundle once made a CSS fix look broken and a layout change look
 * ignored. Two mtimes settle it.
 */
export async function distFreshness(base) {
  const src = join(base, "src");
  const dist = join(base, "dist", "assets");
  const newest = async (directory) => {
    let latest = 0;
    let name = "";
    const walk = async (current) => {
      let entries = [];
      try {
        entries = await readdir(current, { withFileTypes: true });
      } catch {
        return;
      }
      for (const entry of entries) {
        const path = join(current, entry.name);
        if (entry.isDirectory()) {
          await walk(path);
        } else {
          const info = await stat(path).catch(() => null);
          if (info && info.mtimeMs > latest) {
            latest = info.mtimeMs;
            name = path.slice(base.length + 1);
          }
        }
      }
    };
    await walk(directory);
    return { at: latest, name };
  };
  const [source, bundle] = await Promise.all([newest(src), newest(dist)]);
  if (source.at === 0) return null; // no sources here: nothing to compare
  if (bundle.at === 0) {
    return `no bundle in ${join(base, "dist")} (run npm run build)`;
  }
  if (source.at > bundle.at) {
    const at = (ms) => new Date(ms).toTimeString().slice(0, 5);
    return `frontend/dist is older than frontend/src (${source.name} ${at(source.at)} > ${bundle.name} ${at(bundle.at)}) — run npm run build`;
  }
  return null;
}

async function reachable(url) {
  try {
    const response = await fetch(url, { signal: AbortSignal.timeout(3000) });
    return { ok: true, status: response.status };
  } catch (error) {
    // `fetch failed` / `TypeError` tells nobody anything; the cause is what you act on.
    const cause = error?.cause?.code ?? error?.cause?.message ?? "";
    const label = error?.message === "fetch failed" && cause ? `fetch failed: ${cause}` : String(error?.message ?? error);
    return { ok: false, status: label };
  }
}

/**
 * The reasons this configuration cannot work.
 *
 * `root`/`sheet` are only checked when both are given: a script that writes its own
 * fixture does not own a serve root.
 */
export async function check({ api, root, sheet, cdp, dist }) {
  const problems = [];
  if (api) {
    const endpoints = await loadEndpoints().catch(() => ({}));
    const sheetsUrl = `${api.replace(/\/$/, "")}${endpoints.listFiles ?? "/files"}`;
    const result = await reachable(sheetsUrl);
    if (!result.ok) problems.push(`no serve at ${sheetsUrl} (${result.status})`);
    else {
      // The server publishes its routes; a path it does not list is a typo we made, not a
      // server that is down.
      for (const missing of await unadvertised(api, endpoints)) {
        problems.push(`the server has no route ${missing} (see scripts/endpoints.json)`);
      }
    }
  }
  if (cdp) {
    const versionUrl = `${cdp.replace(/\/$/, "")}/json/version`;
    const result = await reachable(versionUrl);
    if (!result.ok) problems.push(`no Chrome at ${versionUrl} (${result.status})`);
  }
  if (dist) {
    const base = new URL("../../", import.meta.url).pathname.replace(/\/$/, "");
    const stale = await distFreshness(base);
    if (stale) problems.push(stale);
  }
  if (root && sheet) {
    const path = `${root.replace(/\/$/, "")}/${sheet}`;
    try {
      await access(path);
    } catch {
      problems.push(`fixture missing: ${path} (does that serve root hold the sheet?)`);
    }
  }
  return problems;
}

/** `check()` plus the way out: print what is wrong, then exit with a distinct code. */
export async function preflight({ name, api, root, sheet, cdp, dist, apiEnv }) {
  if (process.env.CSVX_E2E_NO_PREFLIGHT === "1") return;
  const problems = await check({ api, root, sheet, cdp, dist });
  if (problems.length > 0) {
    console.error(`\n${name}: preflight failed`);
    for (const problem of problems) console.error(`  - ${problem}`);
    // Only the advice that matches the problem: a wall of commands trains people to ignore it.
    const text = problems.join("\n");
    console.error("\nfix one of these:");
    if (api && /serve/.test(text)) {
      const host = api.replace(/^https?:\/\//, "").replace(/\/$/, "");
      console.error(
        `  serve: ./target/debug/csvx serve --root ${root ?? "<dir>"} --addr ${host}`,
      );
      if (apiEnv) console.error(`  or use the one you have: ${apiEnv}=<your-url> npm run <script>`);
    }
    if (cdp && /Chrome/.test(text)) {
      console.error(`  Chrome: --headless=new --remote-debugging-port=${cdp.split(":").pop()}`);
    }
    if (dist && /dist/.test(text)) console.error("  bundle: npm run build");
    if (/fixture missing/.test(text)) console.error(`  fixture: put ${sheet} under ${root}`);
    console.error("or set CSVX_E2E_NO_PREFLIGHT=1 to skip this check.");
    process.exit(2);
  }
  console.log(
    `${name}: preflight ok${api ? ` api=${api}` : ""}${root ? ` root=${root}` : ""}${
      sheet ? ` sheet=${sheet}` : ""
    }${cdp ? ` cdp=${cdp}` : ""}`,
  );
}

// `node scripts/lib/preflight.mjs --self-test`: prove the checks report the right thing
// without needing a real serve. A checker that silently passes would be worse than none.
if (process.argv[1] && import.meta.url === `file://${process.argv[1]}` && process.argv.includes("--self-test")) {
  const { createServer } = await import("node:http");
  const { mkdtemp, writeFile } = await import("node:fs/promises");
  const { tmpdir } = await import("node:os");
  const { join } = await import("node:path");

  const { loadEndpoints } = await import("./endpoints.mjs");
  const known = Object.values(await loadEndpoints());
  const server = createServer((request, response) => {
    if (!known.includes(request.url?.split("?")[0])) {
      // Unknown routes answer 404 for every method, like the real serve.
      response.writeHead(404, { "content-type": "application/json" });
      response.end(JSON.stringify({ endpoints: known }));
      return;
    }
    if (known.includes(request.url?.split("?")[0]) || request.url === "/json/version") {
      response.writeHead(200, { "content-type": "application/json" });
      response.end("{}");
      return;
    }
    response.writeHead(404);
    response.end("no");
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const base = `http://127.0.0.1:${server.address().port}`;
  const dir = await mkdtemp(join(tmpdir(), "preflight-"));
  await writeFile(join(dir, "t.csv"), "id\n1\n");
  const deadPort = base.replace(/:\d+$/, ":9");

  const cases = [
    ["everything present", { api: base, cdp: base, root: dir, sheet: "t.csv" }, 0],
    ["serve down", { api: deadPort }, 1],
    ["chrome down", { cdp: deadPort }, 1],
    ["fixture missing", { root: dir, sheet: "nope.csv" }, 1],
    ["nothing configured", {}, 0],
  ];
  let failures = 0;
  for (const [name, options, expected] of cases) {
    const problems = await check(options);
    const ok = problems.length === expected;
    console.log(`${ok ? "PASS" : "FAIL"} ${name} → ${problems.length} problem(s)`);
    for (const problem of problems) console.log(`    · ${problem}`);
    failures += ok ? 0 : 1;
  }
  // A fake checkout: one source file newer than the bundle must be reported.
  const { mkdir, utimes } = await import("node:fs/promises");
  const fake = await mkdtemp(join(tmpdir(), "preflight-dist-"));
  await mkdir(join(fake, "src"), { recursive: true });
  await mkdir(join(fake, "dist", "assets"), { recursive: true });
  await writeFile(join(fake, "src", "app.ts"), "x");
  await writeFile(join(fake, "dist", "assets", "index.js"), "x");
  const hourAgo = new Date(Date.now() - 3600_000);
  await utimes(join(fake, "dist", "assets", "index.js"), hourAgo, hourAgo);
  const stale = await distFreshness(fake);
  console.log(
    `${stale && stale.includes("npm run build") ? "PASS" : "FAIL"} an old bundle is reported · ${stale}`,
  );
  failures += stale && stale.includes("npm run build") ? 0 : 1;
  // Strictly in the future of the source file: equal timestamps are a coin flip.
  const rebuilt = new Date(Date.now() + 5000);
  await utimes(join(fake, "dist", "assets", "index.js"), rebuilt, rebuilt);
  const fresh = await distFreshness(fake);
  console.log(`${fresh === null ? "PASS" : "FAIL"} a rebuilt bundle is accepted · ${fresh}`);
  failures += fresh === null ? 0 : 1;

  const down = await check({ api: deadPort });
  {
    const first = down[0] ?? "";
    const honest = first.includes("ECONNREFUSED") || first.includes("fetch failed");
    console.log(
      `${honest ? "PASS" : "FAIL"} a refused connection says so · ${first}`,
    );
    failures += honest ? 0 : 1;
  }
  const namesUrl = down.join(" ").includes(`http://127.0.0.1:9/files`);

  // A path the server does not list must be reported before anything times out.
  const { unadvertised: unadvertisedForTest } = await import("./endpoints.mjs");
  const wrong = await unadvertisedForTest(base, { madeUp: "/made-up-path" });
  const wrongOk = wrong.length === 1 && wrong[0].includes("/made-up-path");
  console.log(`${wrongOk ? "PASS" : "FAIL"} an invented path is caught · ${JSON.stringify(wrong)}`);
  failures += wrongOk ? 0 : 1;
  console.log(`${namesUrl ? "PASS" : "FAIL"} the failure names the URL it tried`);
  failures += namesUrl ? 0 : 1;
  server.close();
  console.log(`preflight_self_test_failures=${failures}`);
  process.exit(failures === 0 ? 0 : 1);
}
