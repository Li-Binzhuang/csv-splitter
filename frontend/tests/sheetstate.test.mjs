// Closing a sheet must take its local state with it.
import test from "node:test";
import assert from "node:assert/strict";
import { forgetSheet, withoutPath, FORGET_KEYS } from "../src/lib/sheetstate.ts";

function store(initial = {}) {
  const map = new Map(Object.entries(initial));
  return {
    map,
    getItem: (key) => (map.has(key) ? map.get(key) : null),
    setItem: (key, value) => map.set(key, value),
    removeItem: (key) => map.delete(key),
  };
}

test("one path disappears, the others stay", () => {
  const next = withoutPath({ "a.csv": { where: "x" }, "b.csv": { where: "y" } }, "a.csv");
  assert.deepEqual(next, { "b.csv": { where: "y" } });
  assert.equal(withoutPath(null, "a.csv"), null);
});

test("closing a sheet clears view, lock and history", () => {
  const storage = store({
    "csvx.view.v1": JSON.stringify({ "a.csv": { where: "city=CDMX", order: "" }, "b.csv": { where: "", order: "" } }),
    "csvx.locked.v1": JSON.stringify({ "a.csv": true }),
    "csvx.viewhistory.v1": JSON.stringify({ "a.csv": [{ where: "x", order: "" }] }),
  });
  const result = forgetSheet("a.csv", storage);
  assert.deepEqual(result.removed.sort(), ["csvx.locked.v1", "csvx.viewhistory.v1"]);
  assert.deepEqual(result.changed, ["csvx.view.v1"]);
  assert.deepEqual(JSON.parse(storage.getItem("csvx.view.v1")), { "b.csv": { where: "", order: "" } });
  assert.equal(storage.getItem("csvx.locked.v1"), null);
  assert.equal(storage.getItem("csvx.viewhistory.v1"), null);
});

test("a key that is already clean is left alone", () => {
  const storage = store({ "csvx.view.v1": JSON.stringify({ "b.csv": { where: "", order: "" } }) });
  const result = forgetSheet("a.csv", storage);
  assert.deepEqual(result, { changed: [], removed: [] });
});

test("broken json is skipped, not thrown", () => {
  const storage = store({ "csvx.view.v1": "not json" });
  assert.deepEqual(forgetSheet("a.csv", storage), { changed: [], removed: [] });
  assert.deepEqual([...FORGET_KEYS].length, 3);
});

test("closing with staged edits warns, and discards only on the second click", async () => {
  const { closeGuardMessage, discardArmed, CLOSE_DISCARD_MS } = await import("../src/lib/sheetstate.ts");
  assert.match(closeGuardMessage(2), /还有 2 条未应用的编辑/);
  assert.equal(closeGuardMessage(0), "");
  assert.equal(discardArmed(null, 1000), false);
  assert.equal(discardArmed(1000, 1000 + CLOSE_DISCARD_MS - 1), true);
  assert.equal(discardArmed(1000, 1000 + CLOSE_DISCARD_MS), false);
});

test("discarding a staged edit says the file did not change", async () => {
  const { cancelStagedMessage } = await import("../src/lib/sheetstate.ts");
  assert.match(cancelStagedMessage(), /放弃这次编辑/);
  assert.match(cancelStagedMessage(), /文件没有改动/);
});

test("the preview answers Esc and Ctrl+Enter, and nothing else", async () => {
  const { previewKeyAction } = await import("../src/lib/sheetstate.ts");
  assert.equal(previewKeyAction({ key: "Escape" }), "discard");
  assert.equal(previewKeyAction({ key: "Escape", ctrlKey: true }), null);
  assert.equal(previewKeyAction({ key: "Enter", ctrlKey: true }), "apply");
  assert.equal(previewKeyAction({ key: "Enter", metaKey: true }), "apply");
  assert.equal(previewKeyAction({ key: "Enter", ctrlKey: true, shiftKey: true }), null);
  assert.equal(previewKeyAction({ key: "Enter" }), null);
  assert.equal(previewKeyAction({ key: "a" }), null);
});
