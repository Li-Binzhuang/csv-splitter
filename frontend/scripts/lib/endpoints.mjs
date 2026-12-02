// One place that knows the HTTP paths the harnesses use.
//
// The preflight once probed `/sheets`, which this server has never had: the check then
// reported "no serve" while a healthy serve was answering. Guessing a path is cheap to
// write and expensive to debug, so the paths live in `scripts/endpoints.json` and are
// compared against the list the server itself advertises.
import { readFile } from "node:fs/promises";

const manifest = new URL("../../../scripts/endpoints.json", import.meta.url);

/** @returns {Promise<Record<string, string>>} name → path */
export async function loadEndpoints() {
  const parsed = JSON.parse(await readFile(manifest, "utf8"));
  const endpoints = parsed?.endpoints;
  if (!endpoints || typeof endpoints !== "object") {
    throw new Error(`${manifest.pathname} has no "endpoints" object`);
  }
  return endpoints;
}

/** The path for `name`, failing loudly instead of inventing one. */
export async function endpointPath(name) {
  const endpoints = await loadEndpoints();
  const path = endpoints[name];
  if (!path) {
    throw new Error(`unknown endpoint ${JSON.stringify(name)} (known: ${Object.keys(endpoints).join(", ")})`);
  }
  return path;
}

/**
 * Paths in the manifest that the running server does not have.
 *
 * The 404 body lists *some* routes, but only the GET ones, so that list alone would call
 * every write endpoint a typo. Existence is therefore probed directly: a real route answers
 * with 200/400/405, an invented one answers 404 for both GET and POST.
 */
export async function unadvertised(api, endpoints) {
  const base = api.replace(/\/$/, "");
  const status = async (path, method) => {
    try {
      const response = await fetch(`${base}${path}`, { method, signal: AbortSignal.timeout(3000) });
      return response.status;
    } catch {
      return 0; // network trouble: the reachability check already reports that
    }
  };
  const missing = [];
  for (const [name, path] of Object.entries(endpoints)) {
    if (path === "/") continue; // the page
    const get = await status(path, "GET");
    if (get !== 404) continue;
    const post = await status(path, "POST");
    if (post !== 404) continue;
    missing.push(`${name}=${path}`);
  }
  return missing;
}
