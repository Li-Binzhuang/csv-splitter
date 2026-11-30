// Release check: the built bundle must be self-contained, reference real assets
// and carry no telemetry. Runs after `npm run build` (npm run release).
import { readFileSync, existsSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const dist = resolve(here, "..", "dist");
const index = join(dist, "index.html");

const problems = [];
if (!existsSync(index)) {
  console.error("missing frontend/dist/index.html — run `npm run build` first");
  process.exit(1);
}

const html = readFileSync(index, "utf8");
if (!html.includes('id="root"')) problems.push("index.html lost the #root mount point");

const assets = [...html.matchAll(/\/(assets\/[A-Za-z0-9._-]+\.(?:js|css))/g)].map((m) => m[1]);
if (assets.length === 0) problems.push("index.html references no built asset");

let totalBytes = 0;
for (const asset of assets) {
  const path = join(dist, asset);
  if (!existsSync(path)) {
    problems.push(`referenced asset is missing: ${asset}`);
    continue;
  }
  const size = statSync(path).size;
  totalBytes += size;
  if (size === 0) problems.push(`asset is empty: ${asset}`);
}

// No telemetry: the product promise is a loopback-only workbench.
const forbidden = ["google-analytics", "googletagmanager", "sentry.io", "segment.io", "hotjar"];
for (const asset of assets) {
  const path = join(dist, asset);
  if (!existsSync(path) || !asset.endsWith(".js")) continue;
  const text = readFileSync(path, "utf8");
  for (const needle of forbidden) {
    if (text.includes(needle)) problems.push(`${asset} contains ${needle}`);
  }
}

if (problems.length > 0) {
  for (const problem of problems) console.error(`release check: ${problem}`);
  process.exit(1);
}

console.log(
  `release check ok: ${assets.length} asset(s), ${(totalBytes / 1024).toFixed(1)} kB total, no telemetry`,
);
