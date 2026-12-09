// A write notice belongs to the sheet that was written. Leaving it on screen after a tab switch let
// someone press 撤销 on an untouched sheet and take back an edit made in the other tab, while the
// sentence still said 已撤销上一步 — seen in a two-tab walkthrough.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const source = readFileSync(new URL("../src/components/DataTable.tsx", import.meta.url), "utf8");

test("switching sheets clears the notice and its undo offer", () => {
  const effect = source.match(/useEffect\(\(\) => \{[\s\S]{0,400}?\}, \[path\]\);/);
  assert.ok(effect, "a path-keyed effect must exist");
  const body = effect[0];
  for (const reset of ["setNoticeText(\"\")", "setNoticeUndo(null)", "setNoticeSeq("]) {
    assert.ok(body.includes(reset), `the effect must reset ${reset}`);
  }
});

test("the toolbar speaks the interface's language", () => {
  assert.match(source, /↶ 撤销/);
  assert.match(source, /↷ 重做/);
  assert.doesNotMatch(source, /↶ undo/);
  assert.doesNotMatch(source, /↷ redo/);
});
