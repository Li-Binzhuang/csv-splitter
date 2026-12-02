// The app and the test harnesses must be talking about the same endpoints.
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { PATHS, KNOWN_PATHS } from "../src/lib/paths.ts";

const repoManifest = new URL("../../scripts/endpoints.json", import.meta.url);
const appCopy = new URL("../src/lib/endpoints.generated.ts", import.meta.url);

test("the generated copy matches the repo manifest", async () => {
  const source = JSON.parse(await readFile(repoManifest, "utf8")).endpoints;
  const generated = await readFile(appCopy, "utf8");
  for (const [name, path] of Object.entries(source)) {
    assert.ok(generated.includes(`${name}: ${JSON.stringify(path)}`), `${name}=${path} missing from the generated copy`);
  }
  assert.equal((generated.match(/^  \w+: /gm) ?? []).length, Object.keys(source).length);
});

test("the paths the app builds are the documented ones", () => {
  assert.equal(PATHS.rows, "/rows");
  assert.equal(PATHS.export, "/export");
  assert.equal(PATHS.journal, "/journal");
  assert.equal(PATHS.listFiles, "/files");
});

test("every path is absolute and unique", () => {
  const values = KNOWN_PATHS;
  assert.ok(values.length >= 20, String(values.length));
  for (const value of values) assert.match(value, /^\/[a-z]+$/);
  assert.equal(new Set(values).size, values.length, "two names pointing at one path is a copy/paste bug");
});
