// A 5,000,000-row sheet cannot leave in one file: the endpoint stops at 100,000 rows.
// Saying "the first 100,000 rows" is honest but useless on its own — the question a person
// actually has is "so how do I get the rest?". Answer it with the volumes themselves.

import { EXPORT_LIMIT } from "./filteredexport.ts";

export interface ExportPart {
  /** 1-based volume number. */
  index: number;
  /** Rows to skip before this volume starts. */
  start: number;
  /** Rows in this volume. */
  count: number;
  /** "第 2 卷 · 第 100,001–200,000 行" */
  label: string;
}

/** Split `total` rows into volumes of at most `limit` rows. */
export function exportParts(total: number, limit: number = EXPORT_LIMIT): ExportPart[] {
  const rows = Math.max(0, Math.floor(total));
  const size = Math.max(1, Math.floor(limit));
  if (rows === 0) return [];
  const parts: ExportPart[] = [];
  for (let start = 0, index = 1; start < rows; start += size, index += 1) {
    const count = Math.min(size, rows - start);
    parts.push({
      index,
      start,
      count,
      label: partLabel(index, start + 1, start + count),
    });
  }
  return parts;
}

export function partLabel(index: number, first: number, last: number): string {
  return `第 ${index} 卷 · 第 ${first.toLocaleString()}–${last.toLocaleString()} 行`;
}

/** One sentence the dialog shows above the list. */
export function partsLead(total: number, limit: number = EXPORT_LIMIT): string {
  const parts = exportParts(total, limit);
  if (parts.length === 0) return "这张表没有可导出的行";
  if (parts.length === 1) {
    return `一次就能导完：${total.toLocaleString()} 行，没有超过 ${limit.toLocaleString()} 行的上限`;
  }
  return `导出接口每次最多 ${limit.toLocaleString()} 行，${total.toLocaleString()} 行需要分 ${parts.length} 次，每次下载一卷`;
}

/** `orders-part2.csv` / `orders-part2.xlsx` — never the same name twice. */
export function partFileName(path: string, format: string, index: number, encoding?: string): string {
  const base = (path.split("/").pop() ?? path).replace(/\.[^.]+$/, "");
  const suffix = encoding && encoding.toLowerCase() !== "utf-8" ? `-${encoding.toLowerCase()}` : "";
  return `${base}-part${index}${suffix}.${format}`;
}
