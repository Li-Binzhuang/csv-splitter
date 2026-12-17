// 「按块数拆分」的两条界面规则：输出名可改、压缩格式不少列。
//
// 后端 `/split` 早就接受 gz/zst/bz2/xz/zip，界面只列了前三种——用户拿不到 bz2，也不知道
// 有 zip。输出名则是写死的：同一份表要拆成「小块/大块」两份归档，只能换输入文件。
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  SPLIT_FORMATS,
  chunkArchiveName,
  splitArchiveTarget,
  splitSizeBytes,
} from "../src/lib/merge.ts";

test("the format list is exactly what /split accepts", () => {
  assert.deepEqual([...SPLIT_FORMATS], ["none", "gz", "zst", "bz2", "xz", "zip"]);
});

test("a typed archive name wins over the derived one", () => {
  assert.equal(splitArchiveTarget("big-split.tar", "data/t.csv"), "big-split.tar");
  assert.equal(splitArchiveTarget("  padded.tar  ", "data/t.csv"), "padded.tar", "首尾空白要剪掉");
});

test("an empty name falls back to the name derived from the input", () => {
  assert.equal(splitArchiveTarget("", "data/t.csv"), chunkArchiveName("data/t.csv"));
  assert.equal(splitArchiveTarget("   ", "data/t.csv"), chunkArchiveName("data/t.csv"));
  assert.equal(splitArchiveTarget("", "data/t.csv"), "t-split.tar");
});

test("a size budget is turned into the byte count the route wants", () => {
  assert.equal(splitSizeBytes(1), 1048576, "1 MB 是 2^20 字节，不是 10^6");
  assert.equal(splitSizeBytes(8), 8388608);
  assert.equal(splitSizeBytes(0.5), 524288);
  assert.equal(splitSizeBytes(0), 1048576, "0 或负数回落到 1 MB，别给后端一个 0 预算");
});

test("size mode sends a budget instead of a block count", () => {
  const dialog = readFileSync(new URL("../src/components/MergeSplitDialog.tsx", import.meta.url), "utf8");
  assert.match(dialog, /aria-label="拆分方式"/, "两种拆法要能选");
  assert.match(dialog, /aria-label="每卷不超过多少 MB"/, "按大小要有 MB 字段");
  assert.ok(
    dialog.includes('splitMode === "size" ? { size: splitSizeBytes(sizeMb) } : {}'),
    "选了按大小才发 size",
  );
});

test("the dialog offers every format and an editable output name", () => {
  const source = readFileSync(new URL("../src/components/MergeSplitDialog.tsx", import.meta.url), "utf8");
  assert.match(source, /SPLIT_FORMATS\.map\(/, "格式下拉必须由 SPLIT_FORMATS 生成，否则列表会再次落后于后端");
  assert.match(source, /aria-label="输出归档路径"/, "输出名必须能改");
  assert.match(source, /splitArchiveTarget\(archiveName, path\)/, "运行时要走用户改过的名字");
});
