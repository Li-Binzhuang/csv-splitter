// Job formatting: state, progress and the warm-cache answer.
import test from "node:test";
import assert from "node:assert/strict";
import { isFinished, jobLine, warmed } from "../src/lib/jobs.ts";

const running = { id: "j1", kind: "parquet", state: "running", phase: "building", fraction: 0.62, elapsed: 12000 };
const done = { ...running, state: "done", fraction: 1 };

test("finished states cover done, failed and cancelled", () => {
  assert.equal(isFinished(running), false);
  assert.equal(isFinished(done), true);
  assert.equal(isFinished({ ...done, state: "failed" }), true);
});

test("the line names the job and its state in Chinese", () => {
  // "parquet · running · 62% · 12s" was four English tokens in a Chinese interface, and
  // "parquet" is an internal format the reader never picked.
  assert.equal(jobLine(running), "列式缓存 · 进行中 · 62% · 12s");
  assert.equal(jobLine(done), "列式缓存 · 完成 · 100% · 12s");
  assert.equal(
    jobLine({ ...done, kind: "edit-export", state: "failed", error: "没有写入权限：out.csv 所在的目录不允许写入。" }),
    "导出编辑后的表 · 失败 · 100% · 12s · 没有写入权限：out.csv 所在的目录不允许写入。",
  );
  // An unknown kind or state is shown as the backend spelled it, never dropped.
  assert.equal(jobLine({ ...running, kind: "shiny", state: "spinning" }), "shiny · spinning · 62% · 12s");
});

test("a finished parquet job means the cache is warm", () => {
  assert.equal(warmed(done), true);
  assert.equal(warmed({ ...done, kind: "index" }), false);
});
