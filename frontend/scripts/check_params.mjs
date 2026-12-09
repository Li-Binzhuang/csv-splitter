#!/usr/bin/env node
// Every parameter the front-end sends must be one the route accepts.
//
// A live server is the only source of truth here: /spec lists the parameters each path
// allows, and serve.rs rejects anything else with "unknown parameter". A typo therefore does
// not degrade a feature, it removes it — `col` sent as `column` made 单元格详情 answer
// "column not found" for weeks. This script compares what api.ts sends with what /spec allows.
//
// Usage: node scripts/check_params.mjs [base-url]   (default http://127.0.0.1:8927)
import { readFileSync } from "node:fs";

const base = (process.argv[2] ?? "http://127.0.0.1:8927").replace(/\/$/, "");
const api = readFileSync(new URL("../src/lib/api.ts", import.meta.url), "utf8");
const endpoints = readFileSync(new URL("../src/lib/endpoints.generated.ts", import.meta.url), "utf8");

const byKey = new Map([...endpoints.matchAll(/(\w+): "([^"]+)"/g)].map((m) => [m[1], m[2]]));
const spec = await (await fetch(`${base}/spec`)).json();
// A POST route may take parameters the GET form does not (writeOnlyParams); a caller may use
// either, so the allowed set is the union of both lists for that path.
const allowed = new Map(Object.entries(spec.params ?? {}));
for (const [route, names] of Object.entries(spec.writeOnlyParams ?? {})) {
  const merged = new Set([...(allowed.get(route) ?? []), ...names]);
  allowed.set(route, [...merged]);
}

/** `request(PATHS.rows, { path, start })` or `request("/replace", { find })`. */
const calls = [
  ...api.matchAll(/request\(\s*PATHS\.(\w+)\s*(?:,\s*\{([^{}]*)\})?/g),
  ...api.matchAll(/request\(\s*"(\/[a-z-]+)"\s*(?:,\s*\{([^{}]*)\})?/g),
];
const problems = [];
for (const [, key, body] of calls) {
  const endpoint = byKey.get(key) ?? (key.startsWith("/") ? key : undefined);
  if (!endpoint) {
    problems.push(`PATHS.${key} 没有对应的接口路径`);
    continue;
  }
  const sentHere = [...(body ?? "").matchAll(/(?:^|,)\s*([a-zA-Z][\w-]*)\s*:/g)].map((m) => m[1]);
  if (sentHere.length === 0) continue;
  if (!allowed.has(endpoint)) continue; // /download and friends take no named parameters
  const ok = new Set(allowed.get(endpoint));
  for (const name of sentHere) {
    if (!ok.has(name)) problems.push(`${endpoint} 收到 ${name}，但只接受 ${[...ok].join(", ")}`);
  }
}

if (problems.length === 0) {
  console.log(`params=ok (${calls.length} 个调用点)`);
  process.exit(0);
}
console.error("参数与接口不一致：");
for (const line of problems) console.error("  -", line);
process.exit(1);
