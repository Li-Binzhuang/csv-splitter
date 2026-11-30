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

/** "parquet · 62% · 12s" — the one-line status a notice can show. */
export function jobLine(job: JobStatus): string {
  const percent = Math.max(0, Math.min(100, Math.round(job.fraction * 100)));
  const seconds = Math.max(0, Math.round(job.elapsed / (job.elapsed > 1000 ? 1000 : 1)));
  const base = `${job.kind} · ${job.state} · ${percent}% · ${seconds}s`;
  return job.state === "failed" && job.error ? `${base} · ${job.error}` : base;
}

/** The cache is ready when the parquet job says done. */
export function warmed(job: JobStatus): boolean {
  return job.kind === "parquet" && job.state === "done";
}
