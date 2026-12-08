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

// A cancelled 300 MB download must not start from zero: the endpoint answers Range.
test("a partial archive asks only for the tail", async () => {
  const { rangeHeader } = await import("../src/lib/zipdownload.ts");
  assert.equal(rangeHeader({ received: 0, total: 1000 }), null, "还没开始就别发 Range");
  assert.equal(rangeHeader({ received: 400, total: 1000 }), "bytes=400-");
  assert.equal(rangeHeader({ received: 1000, total: 1000 }), null, "已经下完");
  // Cross-origin responses may hide Content-Length; a resume must still ask for the tail.
  assert.equal(rangeHeader({ received: 400, total: null }), "bytes=400-");
});

test("206 means append, 200 means the server ignored us and sent it all again", async () => {
  const { resumeOffset } = await import("../src/lib/zipdownload.ts");
  assert.equal(resumeOffset(206, 400), 400);
  assert.equal(resumeOffset(200, 400), 0, "整包重发时必须从零拼，否则 zip 会坏");
  assert.equal(resumeOffset(206, -5), 0);
});

// A stitched file must be proven whole, not hoped whole.
test("a sound archive passes and a corrupted one names the entry", async () => {
  const { buildZip } = await import("../src/lib/zipexport.ts");
  const { verifyZip } = await import("../src/lib/zipdownload.ts");
  const bytes = buildZip([
    { name: "part1.csv", data: new TextEncoder().encode("id,city\n1,Puebla\n") },
    { name: "part2.csv", data: new TextEncoder().encode("id,city\n2,CDMX\n") },
  ]);
  assert.equal(await verifyZip(bytes), null, "自建 zip 应当通过");

  const broken = new Uint8Array(bytes);
  // Flip a byte inside the first entry's data: the CRC no longer matches.
  broken[40] = broken[40] ^ 0xff;
  const verdict = await verifyZip(broken);
  assert.ok(verdict && verdict.includes("校验失败"), String(verdict));
});

test("a truncated file is reported as truncated, not as valid", async () => {
  const { buildZip } = await import("../src/lib/zipexport.ts");
  const { verifyZip } = await import("../src/lib/zipdownload.ts");
  const bytes = buildZip([{ name: "a.csv", data: new TextEncoder().encode("x".repeat(500)) }]);
  const cut = bytes.subarray(0, Math.floor(bytes.length / 2));
  const verdict = await verifyZip(cut);
  assert.ok(verdict && /截断|太小|找不到/.test(verdict), String(verdict));
});

test("a failed resume explains itself instead of saying 'start over'", async () => {
  const { resumeFailureText } = await import("../src/lib/zipdownload.ts");
  const text = resumeFailureText("条目 mid-part1.csv 校验失败（两次下载的内容不一致）");
  assert.match(text, /被改过/, "要说明可能的原因");
  assert.match(text, /从头重下/, "要给出下一步");
  assert.ok(!text.includes("undefined"), String(text));
  assert.match(resumeFailureText(""), /内容对不上/, "空原因也不能留白");
});

// The exact damage a resume can cause: two different archives joined at the halfway mark.
// The tail belongs to another file, so the compressed stream breaks mid-entry.
test("stitching two different archives is rejected, not saved", async () => {
  const { buildZip } = await import("../src/lib/zipexport.ts");
  const { verifyZip } = await import("../src/lib/zipdownload.ts");
  const one = buildZip([{ name: "a.csv", data: new TextEncoder().encode("id\n" + "1\n".repeat(400)) }]);
  const two = buildZip([{ name: "a.csv", data: new TextEncoder().encode("id\n" + "2\n".repeat(400)) }]);
  const cut = Math.floor(one.length / 2);
  const merged = new Uint8Array(one.length);
  merged.set(one.subarray(0, cut), 0);
  merged.set(two.subarray(cut), cut);
  const verdict = await verifyZip(merged);
  assert.ok(verdict, "缝合两代数据必须被拦下");
  assert.match(String(verdict), /校验失败|解压失败|目录|本地头/, String(verdict));
});

// The endpoint names the archive; the browser should use that name, not invent a second one.
test("the served name wins, including a percent-encoded Chinese one", async () => {
  const { filenameFromDisposition } = await import("../src/lib/zipdownload.ts");
  assert.equal(
    filenameFromDisposition(`attachment; filename="__.csv"; filename*=UTF-8''%E8%AE%A2%E5%8D%95-3%E5%8D%B7.zip`),
    "订单-3卷.zip",
  );
  assert.equal(filenameFromDisposition('attachment; filename="mid-3卷.zip"'), "mid-3卷.zip");
  assert.equal(filenameFromDisposition(null), null);
  assert.equal(filenameFromDisposition("inline"), null);
  assert.equal(
    filenameFromDisposition(`attachment; filename="x.zip"; filename*=UTF-8''%E0%A4%A`),
    "x.zip",
    "坏转义要退回普通形式，而不是丢弃名字",
  );
});

// "正在打包…" leaves the user guessing how much is left. The archive's volume count is
// known before the first byte arrives, so the line can say it.
test("the packing line names how many volumes it is writing", async () => {
  const { zipStatusText } = await import("../src/lib/zipdownload.ts");
  assert.equal(
    zipStatusText({ received: 512 * 1024, total: 1024 * 1024 }, false, 25),
    "正在打包 25 卷…50%（512 KB / 1.0 MB）",
  );
  assert.equal(
    zipStatusText({ received: 2048, total: null }, false, 25),
    "正在打包 25 卷…已接收 2.0 KB",
    "an unknown size still names the volumes",
  );
  assert.equal(zipStatusText({ received: 10, total: 10 }, true, 3), "已打包 3 卷（10 B）");
  // No count (an older call site): keep the sentence generic rather than printing "0 卷".
  assert.match(zipStatusText({ received: 1, total: null }, false), /正在打包…/);
  assert.match(zipStatusText({ received: 1, total: 1 }, true), /已打包完成/);
});

// The archive is the bulk path, so a test has to be able to open it and compare bodies
// with the per-volume files. `verifyZip` only says "sound / not sound"; this asks what is
// inside and how big it is.
test("an archive can be opened and its members read back", async () => {
  const { zipMembers } = await import("../src/lib/zipdownload.ts");
  const { buildZip } = await import("../src/lib/zipexport.ts");
  const encoder = new TextEncoder();
  const part1 = encoder.encode("id,amount\n1,1.50\n2,2.50\n3,3.50\n");
  const part2 = encoder.encode("id,amount\n4,4.50\n5,5.50\n");
  const zip = buildZip([
    { name: "big-part1.csv", data: part1 },
    { name: "big-part2.csv", data: part2 },
  ]);
  const members = await zipMembers(zip);
  assert.deepEqual(members.map((member) => member.name), ["big-part1.csv", "big-part2.csv"]);
  assert.deepEqual(members[0].data, part1, "第一卷要逐字节还原");
  assert.deepEqual(members[1].data, part2, "第二卷要逐字节还原");
  const lines = (bytes) => new TextDecoder().decode(bytes).split("\n").filter((line, index, all) => index < all.length - 1 || line !== "").length;
  assert.equal(lines(members[0].data), 4, "表头 + 3 行");
});

test("a truncated archive names the problem instead of returning half a list", async () => {
  const { zipMembers } = await import("../src/lib/zipdownload.ts");
  const { buildZip } = await import("../src/lib/zipexport.ts");
  const zip = buildZip([{ name: "a.csv", data: new TextEncoder().encode("id\n1\n") }]);
  await assert.rejects(() => zipMembers(zip.subarray(0, zip.length - 10)), /目录|截断/);
  await assert.rejects(() => zipMembers(new Uint8Array(3)), /太小/);
});

// "Same size" is not "same file": two volumes can be 5.5 MB each and differ in one field.
// The E2E compares three sides (archive member / per-volume link / what the browser
// saved), so the comparison itself has to be exact and has to survive a missing side.
test("byte comparison is exact, not just by length", async () => {
  const { bytesEqual } = await import("../src/lib/zipdownload.ts");
  const one = new Uint8Array([105, 100, 10, 49, 44, 49, 46, 53, 48]);
  const same = new Uint8Array([105, 100, 10, 49, 44, 49, 46, 53, 48]);
  const repriced = new Uint8Array([105, 100, 10, 49, 44, 49, 46, 53, 49]);
  assert.equal(bytesEqual(one, same), true, "逐字节相同");
  assert.equal(bytesEqual(one, repriced), false, "同样长度、差一个字节，必须报不同（182.90 vs 182.91）");
  assert.equal(bytesEqual(one, one.subarray(0, 8)), false, "长度不同即不同");
  assert.equal(bytesEqual(one, null), false, "缺一卷算不一致，不是抛错");
  assert.equal(bytesEqual(null, undefined), false);
  assert.equal(bytesEqual(new Uint8Array(0), new Uint8Array(0)), true, "两个空文件确实相等");
});
