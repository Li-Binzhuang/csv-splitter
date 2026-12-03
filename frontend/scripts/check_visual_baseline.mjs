// Can the committed visual baseline still describe this build?
//
// The pixel comparison needs the machine that made the baseline (see
// lib/visualrender.mjs). This check needs nothing: it reads the baseline, decodes
// every stored frame, and answers three questions a reviewer would otherwise have to
// trust — is the file intact, does the fixture still hash to what the baseline says,
// and is there a stamp at all? It runs in CI, where no browser will ever match.
//
//   node scripts/check_visual_baseline.mjs           # check
//   node scripts/check_visual_baseline.mjs --self-test
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));

/**
 * Validate a parsed baseline against the fixture text and the expected state names.
 * Pure: the tests pass literals, the CLI passes the file.
 */
export function checkBaseline(baseline, { fixture, states }) {
  const problems = [];
  const stamp = baseline?.stamp ?? {};
  for (const field of ["chrome", "platform"]) {
    if (typeof stamp[field] !== "string" || stamp[field] === "") {
      problems.push(`stamp.${field} missing: a baseline without it cannot be attributed`);
    }
  }
  if (typeof stamp.flags !== "string") {
    problems.push("stamp.flags missing: a baseline measured with unknown flags cannot be compared");
  }
  const build = baseline?.build ?? {};
  for (const field of ["commit", "css", "js"]) {
    if (typeof build[field] !== "string" || build[field] === "") {
      problems.push(`build.${field} missing: the baseline cannot say which build it describes`);
    }
  }
  const fixtureSha = crypto.createHash("sha256").update(fixture).digest("hex").slice(0, 16);
  if (baseline?.fixture?.sha256 !== fixtureSha) {
    problems.push(
      `fixture sha ${baseline?.fixture?.sha256 ?? "(none)"} does not match the fixture text ${fixtureSha}: rebase the baseline`,
    );
  }
  const tolerance = baseline?.tolerance;
  if (typeof tolerance !== "number" || !(tolerance >= 0 && tolerance < 0.5)) {
    problems.push(`tolerance ${JSON.stringify(tolerance)} is not a usable fraction`);
  }
  const present = Object.keys(baseline?.states ?? {});
  for (const name of states) {
    if (!present.includes(name)) problems.push(`state ${name} has no baseline frame`);
  }
  for (const name of present) {
    if (!states.includes(name)) problems.push(`state ${name} is in the baseline but no longer measured`);
    const url = baseline?.states?.[name] ?? "";
    if (!url.startsWith("data:image/png;base64,")) {
      problems.push(`state ${name} is not a PNG data URL`);
      continue;
    }
    const bytes = Buffer.from(url.split(",", 2)[1], "base64");
    const isPng = bytes.length > 8 && bytes.subarray(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]));
    if (!isPng) {
      problems.push(`state ${name} does not decode to a PNG`);
      continue;
    }
    const width = bytes.readUInt32BE(16);
    const height = bytes.readUInt32BE(20);
    if (width < 100 || height < 100) problems.push(`state ${name} is only ${width}x${height}: too small to judge a grid`);
  }
  return problems;
}

/** Every state the E2E measures; exported so the two scripts cannot disagree. */
export const VISUAL_STATES = ["grid-with-cursor", "frozen-divider"];

function fixtureText() {
  // The E2E owns the fixture; read it rather than duplicating it here.
  const source = fs.readFileSync(path.join(here, "check_visual_e2e.mjs"), "utf8");
  const start = source.indexOf("const FIXTURE = [");
  const end = source.indexOf("].join(", start);
  if (start < 0 || end < 0) throw new Error("cannot find the FIXTURE literal in check_visual_e2e.mjs");
  const rows = [...source.slice(start, end).matchAll(/"((?:[^"\\]|\\.)*)"/g)].map((m) => JSON.parse(`"${m[1]}"`));
  return rows.join("\n") + "\n";
}

function selfTest() {
  let failures = 0;
  const check = (name, ok, detail = "") => {
    console.log(`${ok ? "PASS" : "FAIL"} ${name}${detail ? ` — ${detail}` : ""}`);
    if (!ok) failures += 1;
  };
  const png = (w, h) => {
    const bytes = Buffer.alloc(24);
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).copy(bytes, 0);
    bytes.writeUInt32BE(w, 16);
    bytes.writeUInt32BE(h, 20);
    return `data:image/png;base64,${bytes.toString("base64")}`;
  };
  const fixture = "id,city\n1,CDMX\n";
  const good = {
    stamp: { chrome: "Chrome/1", platform: "darwin", flags: "--no-sandbox" },
    build: { commit: "abc", css: "c1", js: "j1" },
    fixture: { sheet: "f.csv", sha256: crypto.createHash("sha256").update(fixture).digest("hex").slice(0, 16) },
    tolerance: 0.001,
    states: { a: png(520, 220) },
  };
  check("an intact baseline passes", checkBaseline(good, { fixture, states: ["a"] }).length === 0);
  check(
    "a stale fixture is reported",
    checkBaseline({ ...good, fixture: { sheet: "f.csv", sha256: "deadbeef" } }, { fixture, states: ["a"] }).some((p) => p.includes("rebase")),
  );
  check(
    "a missing stamp field is reported",
    checkBaseline({ ...good, stamp: { chrome: "Chrome/1" } }, { fixture, states: ["a"] }).some((p) => p.includes("stamp.platform")),
  );
  check(
    "a truncated frame is reported",
    checkBaseline({ ...good, states: { a: "data:image/png;base64,AAAA" } }, { fixture, states: ["a"] }).some((p) => p.includes("does not decode")),
  );
  check(
    "a tiny frame is reported",
    checkBaseline({ ...good, states: { a: png(10, 10) } }, { fixture, states: ["a"] }).some((p) => p.includes("too small")),
  );
  check(
    "an unmeasured state is reported",
    checkBaseline(good, { fixture, states: ["a", "b"] }).some((p) => p.includes("state b")),
  );
  check(
    "an extra state is reported",
    checkBaseline(good, { fixture, states: [] }).some((p) => p.includes("no longer measured")),
  );
  console.log(`visual_baseline_self_test_failures=${failures}`);
  return failures === 0 ? 0 : 1;
}

// Importing this module must not run the check: the E2E imports VISUAL_STATES from it.
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.includes("--self-test")) process.exit(selfTest());

  const file = path.join(here, "visual-baselines.json");
  const baseline = JSON.parse(fs.readFileSync(file, "utf8"));
  const problems = checkBaseline(baseline, { fixture: fixtureText(), states: VISUAL_STATES });
  if (problems.length === 0) {
    console.log(`visual: baseline ok (${VISUAL_STATES.length} states, ${baseline.stamp.chrome} [${baseline.stamp.flags || "no flags"}])`);
    process.exit(0);
  }
  console.log("visual: baseline is not usable:");
  for (const problem of problems) console.log(`  - ${problem}`);
  process.exit(1);
}
