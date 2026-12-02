// The loading line has to move, or it is indistinguishable from a hang.
import test from "node:test";
import assert from "node:assert/strict";
import { busyMessage, loadingMessage } from "../src/lib/loadprogress.ts";

test("first moment: just the file name", () => {
  const message = loadingMessage({ elapsedMs: 120, name: "big.csv" });
  assert.equal(message.text, "正在打开 big.csv…");
  assert.equal(message.spinning, false);
});

test("after a second and a half it admits the wait and spins", () => {
  const message = loadingMessage({ elapsedMs: 2300, name: "big.csv" });
  assert.match(message.text, /已经 2\.3 秒/);
  assert.equal(message.spinning, true);
});

test("a big sheet says why it is slow, and how big", () => {
  const message = loadingMessage({ elapsedMs: 7000, name: "big.csv", total: 5_000_000 });
  assert.match(message.text, /5,000,000 行/);
  assert.match(message.text, /已 7 秒/);
  assert.equal(message.slow, false);
});

test("past ten seconds it becomes an honest escape hatch", () => {
  const message = loadingMessage({ elapsedMs: 12_000, name: "big.csv" });
  assert.equal(message.slow, true);
  assert.match(message.text, /大文件第一次打开会慢一些/);
});

test("no name, no size: still a sentence", () => {
  const message = loadingMessage({ elapsedMs: 7000 });
  assert.match(message.text, /还在读/);
  assert.ok(!message.text.includes("undefined"));
});

test("a button that was pressed says it is working", () => {
  assert.equal(busyMessage("export", 200), "正在导出…");
  assert.match(busyMessage("export", 2500), /已经 2\.5 秒/);
  assert.match(busyMessage("gate", 9000), /扫完整张表/);
  assert.match(busyMessage("write", 8000), /别关页面/);
  // Never a bare number without the verb: the point is to say what is happening.
  for (const op of ["export", "write", "gate"]) {
    assert.match(busyMessage(op, 7000), /正在/);
  }
});
