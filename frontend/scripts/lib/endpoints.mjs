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
 * Paths the harness knows that the running server does not advertise.
 *
 * The server lists its routes in the body of an unknown-endpoint request, which makes the
 * claim checkable instead of trust-based.
 */
export async function unadvertised(api, endpoints) {
  const base = api.replace(/\/$/, "");
  let advertised = null;
  try {
    const response = await fetch(`${base}/__preflight_unknown__`, { signal: AbortSignal.timeout(3000) });
    const body = await response.json();
    advertised = new Set(body?.endpoints ?? []);
  } catch {
    return []; // no list to compare against: the reachability check already covers this
  }
  const missing = [];
  for (const [name, path] of Object.entries(endpoints)) {
    // `/` is the page, `/health` and friends are listed verbatim.
    if (!advertised.has(path)) missing.push(`${name}=${path}`);
  }
  return missing;
}
