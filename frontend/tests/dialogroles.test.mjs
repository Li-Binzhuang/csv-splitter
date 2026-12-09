// Every dialog that floats over the sheet must tell assistive technology what it is. DialogKeys already gives them Esc,
// initial focus and a Tab trap — the ARIA half was missing on fifty of them, so a screen reader announced the sheet
// behind the dialog instead of the dialog.
import test from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const dir = new URL("../src/components/", import.meta.url);
// DialogKeys is the shared behaviour, not a dialog: it renders no section of its own.
const HELPERS = new Set(["DialogKeys.tsx"]);

test("every floating dialog is a dialog to assistive technology", () => {
  const files = readdirSync(dir).filter((name) => name.endsWith("Dialog.tsx"));
  assert.ok(files.length > 40, `expected the dialog family, got ${files.length}`);
  const missing = files
    .filter((name) => !HELPERS.has(name))
    .filter((name) => {
      const source = readFileSync(join(dir.pathname, name), "utf8");
      return !/role="dialog"/.test(source) || !/aria-modal="true"/.test(source);
    });
  assert.deepEqual(missing, [], "这些对话框缺少 role=dialog / aria-modal");
});
