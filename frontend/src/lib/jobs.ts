import { describeError } from "./errors.ts";

// Background jobs (`POST /parquet`, `/index`, `/warm`) return an id; `GET /job` polls it.
// The UI only formats the backend's state machine.

export interface JobStatus {
  id: string;
  kind: string;
  state: string;
  phase: string;
  fraction: number;
  elapsed: number;
  output?: string | null;
  error?: string | null;
}

export function isFinished(job: JobStatus): boolean {
  return job.state === "done" || job.state === "failed" || job.state === "cancelled";
}

/**
 * The job's state in the language of the rest of the interface.
 *
 * The notice used to read "parquet · running · 62% · 12s" — four English tokens in a
 * Chinese UI, and "parquet" is an internal format name the reader never chose.
 */
const KIND_TEXT: Record<string, string> = {
  parquet: "列式缓存",
  index: "建索引",
  warm: "预热缓存",
  split: "拆分",
  copy: "复制",
  dedupe: "去重",
  partition: "分卷",
  concat: "合并",
  columns: "重排列",
  convert: "转码",
  lookup: "查找填充",
  merge: "合并表",
  "edit-export": "导出编辑后的表",
};

const STATE_TEXT: Record<string, string> = {
  queued: "排队中",
  running: "进行中",
  done: "完成",
  failed: "失败",
  cancelled: "已取消",
};

export function jobKindText(kind: string): string {
  return KIND_TEXT[kind] ?? kind;
}

export function jobStateText(state: string): string {
  return STATE_TEXT[state] ?? state;
}

/** "列式缓存 · 进行中 · 62% · 12s" — the one-line status a notice can show. */
export function jobLine(job: JobStatus): string {
  const percent = Math.max(0, Math.min(100, Math.round(job.fraction * 100)));
  const seconds = Math.max(0, Math.round(job.elapsed / (job.elapsed > 1000 ? 1000 : 1)));
  const base = `${jobKindText(job.kind)} · ${jobStateText(job.state)} · ${percent}% · ${seconds}s`;
  // Job errors come from the backend as API text; a reader who never typed a CLI flag should
  // still understand the refusal, so it goes through the same translator as other failures.
  if (job.state === "failed" && job.error) {
    return `${base} · ${describeError({ message: job.error, status: 422 }).message}`;
  }
  return base;
}

/** The cache is ready when the parquet job says done. */
export function warmed(job: JobStatus): boolean {
  return job.kind === "parquet" && job.state === "done";
}
