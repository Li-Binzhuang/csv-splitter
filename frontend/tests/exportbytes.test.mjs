// Which bytes did the user just receive: a copy, or the sheet rebuilt by the engine?
import test from "node:test";
import assert from "node:assert/strict";
import { exportByteNote, exportNotice } from "../src/lib/exportbytes.ts";

test("an untouched, unfiltered csv is a byte copy and says so", () => {
  const note = exportByteNote({ edits: 0 });
  assert.match(note, /按原字节导出/);
  assert.match(note, /逐字节相同/);
});

test("applied edits are named, with the count, before any format claim", () => {
  const note = exportByteNote({ edits: 3 });
  assert.match(note, /按编辑后的值导出/);
  assert.match(note, /3 处编辑/);
  // The count is the point; a re-rendered file must never be called a copy.
  assert.doesNotMatch(note, /逐字节相同/);
});

test("a filter or sort means the file was rebuilt, not copied", () => {
  for (const facts of [{ edits: 0, where: "amount > 10" }, { edits: 0, order: "amount:desc" }]) {
    const note = exportByteNote(facts);
    assert.match(note, /重新生成/);
    assert.doesNotMatch(note, /逐字节相同/);
  }
});

test("xlsx/json/ndjson are conversions even with a clean sheet", () => {
  const note = exportByteNote({ edits: 0, format: "xlsx" });
  assert.match(note, /xlsx/);
  assert.doesNotMatch(note, /逐字节相同/);
  // csv is the only format that can be the source bytes.
  assert.match(exportByteNote({ edits: 0, format: "csv" }), /按原字节导出/);
});

test("a negative edit count is treated as no edits, not as a claim", () => {
  assert.match(exportByteNote({ edits: -1 }), /按原字节导出/);
});

test("a column subset alone is enough to re-render the rows", () => {
  // The 导出列 dialog passes the picked subset; even with no edits and no filter,
  // the file is rebuilt, so it must not be called a byte copy.
  const note = exportByteNote({ edits: 0, columns: "amount,name" });
  assert.match(note, /重新生成/);
  assert.doesNotMatch(note, /逐字节相同/);
  // Picking every column is not a subset: the volume keeps the source bytes.
  assert.match(exportByteNote({ edits: 0, columns: "" }), /按原字节导出/);
});

test("a report is generated, never called a copy of the source file", () => {
  const note = exportByteNote({ edits: 0, generated: "报告" });
  assert.match(note, /生成的报告/);
  assert.match(note, /不是源文件的原字节/);
  assert.doesNotMatch(note, /逐字节相同/);
});

test("a chart PNG is generated from the current view and names the edits it applies", () => {
  const note = exportByteNote({ edits: 2, generated: "PNG 图表" });
  assert.match(note, /PNG 图表/);
  assert.match(note, /2 处编辑/);
  assert.doesNotMatch(note, /按原字节导出/);
  // Blank generated text falls back to the ordinary export sentence.
  assert.match(exportByteNote({ edits: 0, generated: "  " }), /按原字节导出/);
});

test("the composed notice keeps both halves in one line", () => {
  assert.equal(exportNotice("已交给浏览器下载：a.csv", "按原字节导出。"), "已交给浏览器下载：a.csv 按原字节导出。");
  assert.equal(exportNotice("", "按原字节导出。"), "按原字节导出。");
});

test("a row cap on a plain copy stops claiming the whole file", () => {
  // 导出列 defaults to a 100,000-row cap. On a 5M-row sheet the bytes are still a
  // copy, but of a prefix — saying "内容与源文件逐字节相同" would be a lie about the file.
  const capped = exportByteNote({ edits: 0, limit: 100_000, total: 5_000_000 });
  assert.match(capped, /按原字节写出前 100,000 行/);
  assert.match(capped, /表共 5,000,000 行/);
  assert.match(capped, /文件不完整/);
  assert.doesNotMatch(capped, /按原字节导出：/);
  // Nothing above the cap is lost: it is still a full byte copy.
  assert.match(exportByteNote({ edits: 0, limit: 100_000, total: 3 }), /内容与源文件逐字节相同/);
  // Unknown row count cannot be proven to fit, so it must not promise completeness.
  assert.match(exportByteNote({ edits: 0, limit: 1_000, total: null }), /文件不完整/);
  // No cap (0 / absent) keeps the old sentence.
  assert.match(exportByteNote({ edits: 0, limit: 0, total: 5_000_000 }), /内容与源文件逐字节相同/);
});
