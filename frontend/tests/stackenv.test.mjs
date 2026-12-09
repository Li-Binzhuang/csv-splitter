import test from "node:test";
import assert from "node:assert/strict";

import { envCombos } from "../scripts/lib/stackenv.mjs";
import { BIG_SHEET } from "../scripts/lib/sheetfixture.mjs";

const base = { apiPort: "8808", webPort: "4173", cdpPort: "9333", root: "/tmp/csvx-fl" };

test("a small sheet does not print the export-cap combo that would lie about the sheet", () => {
  for (const sheet of ["", "t.csv"]) {
    const lines = envCombos({ ...base, sheet });
    assert.equal(lines.filter((line) => line.includes("CSVX_EC_")).length, 0, `sheet=${sheet}`);
  }
});

test("the big sheet prints exactly one export-cap combo naming it", () => {
  const lines = envCombos({ ...base, sheet: BIG_SHEET });
  const ec = lines.filter((line) => line.includes("CSVX_EC_"));
  assert.equal(ec.length, 1);
  assert.match(ec[0], new RegExp(`CSVX_EC_SHEET=${BIG_SHEET} `));
  assert.match(ec[0], /node scripts\/check_exportcap_e2e\.mjs$/);
});

test("ports and root are the caller's, not hardcoded", () => {
  const lines = envCombos({
    apiPort: "9908",
    webPort: "9909",
    cdpPort: "9910",
    root: "/tmp/elsewhere",
    sheet: BIG_SHEET,
  });
  const all = lines.join("\n");
  assert.match(all, /CSVX_FE_API=http:\/\/127\.0\.0\.1:9908 CSVX_FE_ROOT=\/tmp\/elsewhere /);
  assert.match(all, /CSVX_EC_FRONTEND=http:\/\/127\.0\.0\.1:9909\//);
  assert.match(all, /CSVX_EC_CDP=http:\/\/127\.0\.0\.1:9910/);
  assert.ok(!all.includes("8808") && !all.includes("4173"));
});

test("every combo is a single line, so it can be pasted as-is", () => {
  for (const line of envCombos({ ...base, sheet: BIG_SHEET })) {
    assert.ok(!line.includes("\n"), line);
    assert.ok(line.length > 0);
  }
});
