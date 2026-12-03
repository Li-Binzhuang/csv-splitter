// A long pack needs a number and an exit, so both live in pure functions here.
import test from "node:test";
import assert from "node:assert/strict";
import { formatBytes, zipPercent, zipStatusText } from "../src/lib/zipdownload.ts";

test("sizes read the way people say them", () => {
  assert.equal(formatBytes(0), "0 B");
  assert.equal(formatBytes(512), "512 B");
  assert.equal(formatBytes(1536), "1.5 KB");
  assert.equal(formatBytes(1_472_567), "1.4 MB");
  assert.equal(formatBytes(300 * 1024 * 1024), "300 MB");
});

test("progress is a percentage only when the server gave a total", () => {
  assert.equal(zipPercent({ received: 50, total: 200 }), 25);
  assert.equal(zipPercent({ received: 999, total: 200 }), 100, "越界要夹住");
  assert.equal(zipPercent({ received: 50, total: null }), null);
  assert.equal(zipPercent({ received: 50, total: 0 }), null);
});

test("the status line says what it knows and never invents a total", () => {
  assert.match(zipStatusText({ received: 1024, total: 4096 }), /25%/);
  assert.match(zipStatusText({ received: 1024, total: 4096 }), /1\.0 KB \/ 4\.0 KB/);
  const unknown = zipStatusText({ received: 2048, total: null });
  assert.match(unknown, /已接收 2\.0 KB/);
  assert.ok(!unknown.includes("/"), "没有总数就不该出现除号");
  assert.match(zipStatusText({ received: 4096, total: 4096 }, true), /已打包完成/);
});
