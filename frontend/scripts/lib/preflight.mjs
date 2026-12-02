// Fail fast when the harness points at the wrong place.
//
// Twice now a run spent its first minutes in `timeout waiting for …` because the serve was
// rooted somewhere other than where the script copies its fixture, or because nothing was
// listening at all. A ten-second check that names the URL and the expected file turns that
// into one line you can act on.
import { access } from "node:fs/promises";

async function reachable(url) {
  try {
    const response = await fetch(url, { signal: AbortSignal.timeout(3000) });
    return { ok: true, status: response.status };
  } catch (error) {
    return { ok: false, status: String(error?.name ?? error) };
  }
}

/**
 * @param {{name: string, api?: string, root?: string, sheet?: string, cdp?: string}} options
 * `root`/`sheet` are only checked when both are given: a script that writes its own
 * fixture does not own a serve root.
 */
export async function preflight({ name, api, root, sheet, cdp }) {
  if (process.env.CSVX_E2E_NO_PREFLIGHT === "1") return;
  const problems = [];
  if (api) {
    const sheetsUrl = `${api.replace(/\/$/, "")}/sheets`;
    const result = await reachable(sheetsUrl);
    if (!result.ok) problems.push(`no serve at ${sheetsUrl} (${result.status})`);
  }
  if (cdp) {
    const versionUrl = `${cdp.replace(/\/$/, "")}/json/version`;
    const result = await reachable(versionUrl);
    if (!result.ok) problems.push(`no Chrome at ${versionUrl} (${result.status})`);
  }
  if (root && sheet) {
    const path = `${root.replace(/\/$/, "")}/${sheet}`;
    try {
      await access(path);
    } catch {
      problems.push(`fixture missing: ${path} (does that serve root hold the sheet?)`);
    }
  }
  if (problems.length > 0) {
    console.error(`\n${name}: preflight failed`);
    for (const problem of problems) console.error(`  - ${problem}`);
    console.error(
      "\nstart what you need, e.g.\n" +
        "  ./target/debug/csvx serve --root <dir> --addr 127.0.0.1:8808\n" +
        "  python3 -m http.server 4173   (inside frontend/dist)\n" +
        '  Chrome --headless=new --remote-debugging-port=9333 …\n' +
        "or set CSVX_E2E_NO_PREFLIGHT=1 to skip this check.",
    );
    process.exit(2);
  }
  console.log(
    `${name}: preflight ok${api ? ` api=${api}` : ""}${root ? ` root=${root}` : ""}${
      sheet ? ` sheet=${sheet}` : ""
    }${cdp ? ` cdp=${cdp}` : ""}`,
  );
}
