// Every dialog owes the same keyboard behaviour, so every dialog must carry the component
// that provides it. This is a file-level check: the behaviour itself is observed in the
// browser sweep (frontend/scripts/check_*_e2e.mjs style).
import test from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

test("every dialog wires the shared keyboard contract", () => {
  const dir = new URL("../src/", import.meta.url).pathname;
  const missing = [];
  const walk = (root) => {
    for (const entry of readdirSync(root, { withFileTypes: true })) {
      const path = join(root, entry.name);
      if (entry.isDirectory()) {
        walk(path);
        continue;
      }
      if (!entry.name.endsWith(".tsx")) continue;
      const body = readFileSync(path, "utf8");
      const dialogs = (body.match(/className="dialog-backdrop"/g) ?? []).length;
      const wired = (body.match(/<DialogKeys/g) ?? []).length;
      if (dialogs > wired) missing.push(`${entry.name}: ${dialogs - wired} dialog(s) without DialogKeys`);
    }
  };
  walk(dir);
  assert.deepEqual(missing, [], missing.join("\n"));
});
