// A 5,000,000-row sheet cannot leave in one file: the endpoint stops at 100,000 rows.
// Saying "the first 100,000 rows" is honest but useless on its own — the question a person
// actually has is "so how do I get the rest?". Answer it with the volumes themselves.

import { DEFAULT_PART_LIMIT } from "./exportlimit.ts";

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
export function exportParts(total: number, limit: number = DEFAULT_PART_LIMIT): ExportPart[] {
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
export function partsLead(total: number, limit: number = DEFAULT_PART_LIMIT): string {
  const parts = exportParts(total, limit);
  if (parts.length === 0) return "这张表没有可导出的行";
  if (parts.length === 1) {
    return `一次就能导完：${total.toLocaleString()} 行，没有超过 ${limit.toLocaleString()} 行的上限`;
  }
  // Name the number the server will insist on. "分 50 次" made the reader divide it out
  // themselves; the volume count is the one number the pack request needs, so say it.
  return `这张表需要 ${parts.length} 卷（每卷最多 ${limit.toLocaleString()} 行，共 ${total.toLocaleString()} 行），每次下载一卷`;
}

/**
 * Two or three volumes are still "one click each" work, so the dialog puts them at the
 * top as real download buttons. Past three the list at the bottom is the right place:
 * that many buttons would bury the ZIP option the dialog exists to offer.
 */
export const QUICK_PART_MAX = 3;

export function quickPartLinks(parts: ExportPart[]): ExportPart[] {
  return parts.length >= 2 && parts.length <= QUICK_PART_MAX ? parts : [];
}

/** The pack button says how many files it will put in the archive, not just "a ZIP". */
export function zipPackLabel(parts: number): string {
  const count = Math.max(1, Math.floor(parts));
  return `打包成一个 ZIP 下载（${count} 卷）`;
}

/** `orders-part2.csv` / `orders-part2.xlsx` — never the same name twice. */
export function partFileName(path: string, format: string, index: number, encoding?: string): string {
  // `订单.` (a stem that already ends with a dot) would give `订单.-part1.csv`; strip the
  // dots here so every download goes through the same shape as the single-file export.
  const base = (path.split("/").pop() ?? path).replace(/\.[^.]+$/, "").replace(/\.+$/, "");
  // xlsx/json/ndjson carry their own text encoding, so an encoding suffix there would be a
  // claim the file cannot keep. Only the text formats name one.
  const textFormat = format === "csv" || format === "tsv";
  const suffix =
    textFormat && encoding && encoding.toLowerCase() !== "utf-8" ? `-${encoding.toLowerCase()}` : "";
  return `${base}-part${index}${suffix}.${format}`.replace(/\.{2,}/g, ".");
}

/** What each volume can be, and whether the choice of encoding applies to it. */
export interface PartFormat {
  id: "csv" | "tsv" | "xlsx" | "json" | "ndjson";
  label: string;
  /** xlsx carries its own text encoding; JSON is UTF-8 by definition. */
  encodable: boolean;
}

export const PART_FORMATS: readonly PartFormat[] = [
  { id: "csv", label: "CSV（Excel 可直接打开）", encodable: true },
  { id: "tsv", label: "TSV（制表符分隔）", encodable: true },
  { id: "xlsx", label: "xlsx 工作簿", encodable: false },
  { id: "json", label: "JSON", encodable: false },
  { id: "ndjson", label: "NDJSON（每行一个对象）", encodable: false },
];

export interface PartEncoding {
  id: string;
  label: string;
}

const UTF8: PartEncoding = { id: "utf-8", label: "UTF-8" };
const GBK: PartEncoding = { id: "gbk", label: "GBK（中文 Excel 双击不乱码）" };

/** Offering GBK for xlsx would promise something the file cannot be. */
export function encodingOptionsFor(format: string): PartEncoding[] {
  const entry = PART_FORMATS.find((candidate) => candidate.id === format);
  return entry?.encodable ? [UTF8, GBK] : [UTF8];
}

// --- IQ: 选列 + 打包 + 进度 + 单卷重试 ---------------------------------------

/** `columns=` for the export request: undefined means "every column, as the sheet has them". */
export function partsColumnsParam(selected: readonly string[], all: readonly string[]): string | undefined {
  const picked = selected.filter((name) => all.includes(name));
  if (picked.length === 0 || picked.length === all.length) return undefined;
  return picked.join(",");
}

/** Which columns a volume will actually contain, in the order asked for. */
export function partsColumnOrder(selected: readonly string[], all: readonly string[]): string[] {
  const picked = selected.filter((name) => all.includes(name));
  return picked.length === 0 ? [...all] : picked;
}

export interface BatchState {
  /** Volumes finished, in any order. */
  done: number[];
  /** Volume that failed, with the reason, so only it is retried. */
  failed: { index: number; reason: string }[];
  /** Rows already handed to the browser. */
  rowsDelivered: number;
}

/** The minimum a batch step needs; `ExportPart` satisfies it. */
export interface PartRow {
  index: number;
  count: number;
  start: number;
}

export function emptyBatch(): BatchState {
  return { done: [], failed: [], rowsDelivered: 0 };
}

/** The next volume to deliver: the first that is neither done nor waiting on a retry. */
export function nextPart(parts: readonly PartRow[], state: BatchState): PartRow | null {
  return parts.find((part) => !state.done.includes(part.index)) ?? null;
}

export function recordPartDone(state: BatchState, part: PartRow): BatchState {
  if (state.done.includes(part.index)) return state;
  return {
    done: [...state.done, part.index].sort((a, b) => a - b),
    failed: state.failed.filter((entry) => entry.index !== part.index),
    rowsDelivered: state.rowsDelivered + part.count,
  };
}

export function recordPartFailed(state: BatchState, part: PartRow, reason: string): BatchState {
  return {
    ...state,
    failed: [...state.failed.filter((entry) => entry.index !== part.index), { index: part.index, reason }],
  };
}

/** "卷 3/50 · 已交付 200,000 行" — the number the user can check against the sheet. */
export function batchProgress(parts: readonly PartRow[], state: BatchState): string {
  const total = parts.length;
  if (total === 0) return "";
  const finished = state.done.length;
  return `卷 ${finished}/${total} · 已交付 ${state.rowsDelivered.toLocaleString()} 行`;
}

/** Volumes still to deliver, in order — the retry list reuses this. */
export function pendingParts(parts: readonly PartRow[], state: BatchState): PartRow[] {
  return parts.filter((part) => !state.done.includes(part.index));
}

/**
 * The volume with this 1-based index, or null when the number is outside 1..count.
 *
 * Fifty volumes make a long list; a reader who knows they want volume 37 should be able to
 * type it rather than scroll. The lookup takes what the dialog already computed, so the
 * typed number and the list can never disagree about what "volume 37" means.
 */
export function partAt(parts: readonly ExportPart[], index: number): ExportPart | null {
  if (!Number.isFinite(index)) return null;
  const wanted = Math.floor(index);
  return parts.find((part) => part.index === wanted) ?? null;
}
