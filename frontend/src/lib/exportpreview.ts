// What an export is about to write, said before it happens: "导出 CSV（49,848 行）".
// A filter that matches nothing is the case this exists for — the user should see
// "0 行" in the menu instead of downloading an empty file and wondering why.

import { EXPORT_LIMIT } from "./filteredexport.ts";

export interface ExportHint {
  /** How many rows the file will hold. */
  rows: number;
  /** False when the grid only knows a lower bound (a page that is not the end). */
  exact: boolean;
  /** The per-file cap, so a truncated export says so. */
  limit: number;
}

/** The label for one export menu item, e.g. `导出 CSV（49,848 行）`. */
export function exportHintLabel(base: string, hint: ExportHint | null): string {
  if (!hint || hint.rows <= 0) {
    return hint ? `${base}（0 行：先调整筛选）` : base;
  }
  const rows = hint.rows.toLocaleString();
  if (!hint.exact) {
    return `${base}（≥ ${rows} 行，上限 ${hint.limit.toLocaleString()}）`;
  }
  if (hint.rows > hint.limit) {
    return `${base}（前 ${hint.limit.toLocaleString()} 行 / 共 ${rows} 行）`;
  }
  return `${base}（${rows} 行）`;
}

/**
 * The tooltip on a capped menu item: why the file is short, and what to do about it.
 *
 * "前 100,000 行 / 共 5,000,000 行" states the arithmetic and stops there; a user cannot
 * tell whether the rest is a bug, a setting, or gone.
 */
export function exportCapHint(hint: ExportHint | null): string {
  if (!hint || hint.rows <= hint.limit) return "导出当前视图为文件";
  const rest = hint.rows - hint.limit;
  return `一次最多导出 ${hint.limit.toLocaleString()} 行；另有 ${rest.toLocaleString()} 行不在文件里。要拿全表可用命令行：csvx edit export -o 文件名.csv（一次写完整张表）。`;
}

/** The one-line warning shown when the current view would export nothing. */
export function emptyExportWarning(hint: ExportHint | null): string | null {
  if (!hint || hint.rows > 0) return null;
  return "当前筛选没有任何行，导出的文件会是空的";
}

/** Why an export must not start: only a known-empty view is blocked. */
export function exportBlockedReason(hint: ExportHint | null): string | null {
  if (!hint) return null;
  if (hint.exact && hint.rows === 0) {
    return "当前筛选没有任何行，导出的文件会是空的：先调整筛选再导出。";
  }
  return null;
}

/** How long a started export blocks a second click, in milliseconds. */
export const EXPORT_GUARD_MS = 1500;

/** False while an export is being prepared: a second click must not start another one. */
export function canStartExport(startedAt: number | null, now: number, windowMs = EXPORT_GUARD_MS): boolean {
  if (startedAt === null) return true;
  if (!Number.isFinite(startedAt)) return true;
  return now - startedAt >= windowMs;
}

/** The status-bar line while an export runs. */
export function exportProgressLabel(label: string, rows: number | null): string {
  const count = rows && rows > 0 ? `，${rows.toLocaleString()} 行` : "";
  return `正在导出 ${label}${count}…`;
}

/**
 * The line shown after an export. `confirmed` is false when the browser opened the
 * link and we cannot see the bytes arrive — saying "已导出" there would be a guess.
 */
/**
 * What actually landed in the file.
 *
 * The old label said "已开始下载 CSV，5,000,000 行" — a lie dressed as a summary: only the
 * first 100,000 rows are written, and the user is left wondering where the rest went. Say
 * how many rows the file holds, and how many it does not.
 */
export function exportDoneLabel(
  label: string,
  rows: number | null,
  confirmed: boolean,
  limit = EXPORT_LIMIT,
  name?: string,
): string {
  const total = rows && rows > 0 ? rows : 0;
  const verb = confirmed ? "已导出" : "已开始下载";
  // 「文件在哪」要说出来：浏览器不会把下载路径给页面，但**文件名**是我们定的，
  // 加上「在浏览器的下载文件夹」就足够让人找到它（12-17 PM 要求）。
  const where = name ? ` → ${name}（在浏览器的下载文件夹）` : "";
  if (total === 0) return `${verb} ${label}${where}`;
  if (total > limit) {
    const rest = total - limit;
    return `${verb} ${label} · 前 ${limit.toLocaleString()} 行（共 ${total.toLocaleString()} 行，其余 ${rest.toLocaleString()} 行未包含）${where}`;
  }
  return `${verb} ${label} · ${total.toLocaleString()} 行${where}`;
}

/** The terminal command that repeats an export, for a hand-off or a bug report. */
export function exportCommandLine(url: string, file: string = "export.csv"): string {
  const name = file.trim() === "" ? "export.csv" : file.trim();
  return `curl -o "${name}" "${url}"`;
}
