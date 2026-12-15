// First-run guidance: shown once, before anything has been done to the sheet.
import test from "node:test";
import assert from "node:assert/strict";
import { FIRST_RUN_STEPS, showFirstRun } from "../src/lib/firstrun.ts";

test("a fresh sheet shows the guidance", () => {
  assert.equal(
    showFirstRun({ hasSheet: true, hasFilter: false, hasOrder: false, editCount: 0, dismissed: false }),
    true,
  );
});

test("any real work hides it", () => {
  const base = { hasSheet: true, dismissed: false };
  assert.equal(showFirstRun({ ...base, hasFilter: true, hasOrder: false, editCount: 0 }), false);
  assert.equal(showFirstRun({ ...base, hasFilter: false, hasOrder: true, editCount: 0 }), false);
  assert.equal(showFirstRun({ ...base, hasFilter: false, hasOrder: false, editCount: 1 }), false);
});

test("no sheet, or dismissed, means nothing to guide", () => {
  assert.equal(
    showFirstRun({ hasSheet: false, hasFilter: false, hasOrder: false, editCount: 0, dismissed: false }),
    false,
  );
  assert.equal(
    showFirstRun({ hasSheet: true, hasFilter: false, hasOrder: false, editCount: 0, dismissed: true }),
    false,
  );
});

test("every step is a command the shell can run", () => {
  const ids = FIRST_RUN_STEPS.map((step) => step.id);
  // 目录体检排第一：只开一张表的人永远撞不到它，所以首屏要说一句（12-15 判据：30 秒内知道这台机器还能干这个）。
  assert.deepEqual(ids, ["folder-health", "filter", "panel:stats", "export-sample"]);
  for (const step of FIRST_RUN_STEPS) {
    assert.ok(step.label.length > 0 && step.why.length > 0, step.id);
  }
});
