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

// A dialog holds its own state and applies it on 应用/确定. One that called the parent's
// setter straight from an onChange would apply while the user is still choosing, and the
// 取消 button would then be a lie. No dialog does this today; this keeps it that way.
test("dialogs apply on confirm, never from an onChange handler", () => {
  const dir = new URL("../src/components/", import.meta.url).pathname;
  const offenders = [];
  for (const entry of readdirSync(dir)) {
    if (!entry.endsWith(".tsx") || !entry.includes("Dialog")) continue;
    const body = readFileSync(join(dir, entry), "utf8");
    for (const match of body.matchAll(/onChange=\{[^}]{0,160}?\b(on[A-Z]\w+)\s*\(/g)) {
      offenders.push(`${entry}: ${match[1]}`);
    }
  }
  assert.deepEqual(offenders, [], offenders.join("\n"));
});
