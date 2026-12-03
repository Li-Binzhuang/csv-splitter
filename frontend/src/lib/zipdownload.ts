// Packing fifty volumes is one long request: the server streams the archive while it is
// still producing the volumes, so the user watches a frozen button unless we report the
// bytes as they arrive — and can stop them, because "cancel" is the only escape from a
// 300 MB download started by accident.

export interface ZipProgress {
  /** Bytes received so far. */
  received: number;
  /** Total bytes, when the server said so. */
  total: number | null;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = value >= 100 || unit === 0 ? 0 : 1;
  return `${value.toFixed(digits)} ${units[unit]}`;
}

/** 0–100, or null when the server never said how big the archive is. */
export function zipPercent(progress: ZipProgress): number | null {
  if (!progress.total || progress.total <= 0) return null;
  const ratio = (progress.received / progress.total) * 100;
  return Math.max(0, Math.min(100, Math.round(ratio)));
}

/** One line for the dialog: what is happening, and how far along it is. */
export function zipStatusText(progress: ZipProgress, done = false): string {
  const percent = zipPercent(progress);
  if (done) {
    return progress.total
      ? `已打包完成（${formatBytes(progress.total)}）`
      : `已打包完成（${formatBytes(progress.received)}）`;
  }
  if (percent === null) return `正在打包…已接收 ${formatBytes(progress.received)}`;
  return `正在打包…${percent}%（${formatBytes(progress.received)} / ${formatBytes(progress.total ?? 0)}）`;
}
