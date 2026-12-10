// The empty folder used to be a dead end; every landing state now has one action.
import test from "node:test";
import assert from "node:assert/strict";
import { landingPlan } from "../src/lib/firstscreen.ts";

const base = { loadError: "", fileCount: 3, landing: false, hasRecent: false };

test("an unreadable directory still offers a way out", () => {
  const plan = landingPlan({ ...base, loadError: "serve 没响应" });
  assert.equal(plan.action, "choose-folder");
  assert.match(plan.label, /目录/);
  assert.match(plan.text, /无法读取目录/);
});

test("an empty folder offers a sample before asking where you keep files", () => {
  const plan = landingPlan({ ...base, fileCount: 0 });
  // A first run has nothing to open; the button asks the server for the demo sheet and opens it, so the product shows a
  // table without the reader finding a CSV first.
  assert.equal(plan.action, "create-sample");
  assert.match(plan.label, /示例/);
  assert.match(plan.text, /还没有表格/);
});

test("all tabs closed: reopen, recent first when there is one", () => {
  const recent = landingPlan({ ...base, landing: true, hasRecent: true });
  assert.equal(recent.action, "recent");
  assert.match(recent.label, /最近/);
  const first = landingPlan({ ...base, landing: true, hasRecent: false });
  assert.equal(first.action, "open-first");
});

test("the normal case needs no button at all", () => {
  const plan = landingPlan(base);
  assert.equal(plan.action, "none");
  assert.equal(plan.label, "");
});
