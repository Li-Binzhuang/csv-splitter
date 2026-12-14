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

// 回车只暂存，必须说清「还没写」以及怎么应用——实测按完回车提示栏是空的，用户会以为保存了。
test("staging an edit says it is staged, not saved", async () => {
  const { stagedNotice } = await import("../src/lib/sheetstate.ts");
  const text = stagedNotice("amount", "1234");
  assert.match(text, /已暂存：amount → "1234"/);
  assert.match(text, /⌘\/Ctrl\+回车应用/);
  assert.match(text, /文件还没改/);
  // 长值截断，别把提示栏撑爆。
  const long = stagedNotice("note", "x".repeat(60));
  assert.ok(long.includes("…"), long);
});
