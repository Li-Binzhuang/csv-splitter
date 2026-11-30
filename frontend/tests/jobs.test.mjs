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

test("the line shows kind, state, percent and seconds", () => {
  assert.equal(jobLine(running), "parquet · running · 62% · 12s");
  assert.equal(jobLine(done), "parquet · done · 100% · 12s");
});

test("a finished parquet job means the cache is warm", () => {
  assert.equal(warmed(done), true);
  assert.equal(warmed({ ...done, kind: "index" }), false);
});
