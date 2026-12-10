// A browser script whose default sheet does not exist in the gate never runs there. Three scripts (pivotchart, values, range)
// were found that way, each pointing at a fixture only its author had built. The default is now one shared name, and this
// guard keeps it that way: a hardcoded .csv default must go through fixtureSheet().
import test from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fixtureSheet } from "../scripts/lib/fixture.mjs";

const dir = new URL("../scripts/", import.meta.url);

test("the shared default is the sheet the gate stack creates", () => {
  const saved = { ...process.env };
  delete process.env.CSVX_E2E_SHEET;
  delete process.env.CSVX_ANY_SHEET;
  assert.equal(fixtureSheet("ANY"), "t.csv");
  assert.equal(fixtureSheet("ANY", "big.csv"), "t.csv", "共享默认优先于脚本自己的旧默认");
  process.env.CSVX_E2E_SHEET = "custom.csv";
  assert.equal(fixtureSheet("ANY", "big.csv"), "custom.csv", "环境变量优先");
  process.env.CSVX_ANY_SHEET = "mine.csv";
  assert.equal(fixtureSheet("ANY", "big.csv"), "mine.csv", "脚本自己的覆盖最优先");
  process.env = saved;
});

test("every browser script takes its sheet from the helper", () => {
  const files = readdirSync(dir).filter((name) => /^check_.*e2e.*\.mjs$/.test(name));
  assert.ok(files.length > 20, `expected the browser scripts, got ${files.length}`);
  const hardcoded = [];
  for (const name of files) {
    const source = readFileSync(join(dir.pathname, name), "utf8");
    // A plain `?? "something.csv"` default is exactly the shape that never ran in the gate.
    const match = source.match(/const SHEET\s*=\s*process\.env\.[A-Z_]+_SHEET\s*\?\?\s*"([^"]+\.csv)"/);
    if (match) hardcoded.push(`${name} → ${match[1]}`);
  }
  assert.deepEqual(hardcoded, [], "用 fixtureSheet() 取默认表名，别写死 .csv");
});
