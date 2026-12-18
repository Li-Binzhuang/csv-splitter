// The filtered-export button: one URL that carries exactly the filter and order
// on screen, plus a sentence describing what the file will contain.

import { exportUrl } from "./api.ts";
import { modeParam } from "./filterlogic.ts";
import { describeClause } from "./filterchips.ts";

export interface ExportScope {
  path: string;
  where: string;
  order: string;
  mode?: "all" | "any";
}

import { DEFAULT_EXPORT_LIMIT, normalizeExportLimitAny } from "./exportlimit.ts";

export const EXPORT_LIMIT = DEFAULT_EXPORT_LIMIT;

export function filteredExportUrl(
  scope: ExportScope,
  format?: "csv" | "tsv" | "xlsx" | "json" | "ndjson",
  columns?: string,
  limit: number = EXPORT_LIMIT,
  encoding?: string,
  start?: number,
): string {
  const clause = modeParam(scope.where, scope.mode ?? "all");
  return exportUrl(scope.path, {
    ...clause,
    order: scope.order || undefined,
    columns: columns || undefined,
    limit: normalizeExportLimitAny(limit),
    start,
    format,
    encoding,
  });
}

function describeOrder(order: string): string {
  const parts = order
    .split(",")
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => {
      const [column, direction] = part.split(":");
      const dir = (direction ?? "asc").toLowerCase() === "desc" ? "降序" : "升序";
      return `${column} ${dir}`;
    });
  return parts.join("，");
}

import { refusalParts } from "./refusal.ts";

/** 「筛选：city 等于 Puebla；排序：amount 降序；每卷最多 100,000 行」 */
export function exportCaption(scope: ExportScope, limit: number = EXPORT_LIMIT): string {
  const parts: string[] = [];
  const where = scope.where
    .split("|")
    .map((clause) => clause.trim())
    .filter(Boolean)
    .map(describeClause);
  if (where.length > 0) parts.push(`筛选：${where.join(" 且 ")}`);
  if (scope.order.trim() !== "") parts.push(`排序：${describeOrder(scope.order)}`);
  parts.push(`每卷最多 ${normalizeExportLimitAny(limit).toLocaleString()} 行`);
  return parts.join("；");
}

/**
 * The name a downloaded export should carry.
 *
 * The blob download path used `${fileName}.${format}`, so exporting `orders.csv` as CSV
 * saved `orders.csv.csv`, and a GBK export saved `orders.csv` — identical to the plain one,
 * overwriting it in Downloads. Same rule as the server's `Content-Disposition`: the sheet's
 * stem, the encoding when there is one, then one extension.
 */
export function exportFileName(path: string, format: string, encoding?: string): string {
  const name = path.split("/").pop() ?? "export.csv";
  const stem = name.replace(/\.[^.]*$/, "") || "export";
  const kind = (encoding ?? "").toLowerCase();
  if (format === "csv" && kind && kind !== "utf-8") return `${stem}-${kind}.csv`;
  return `${stem}.${format}`;
}

export function hasFilter(scope: ExportScope): boolean {
  return scope.where.trim() !== "" || scope.order.trim() !== "";
}

/**
 * One request that returns every volume packed as a zip. Fifty volumes cost fifty round
 * trips and fifty browser downloads when fetched one by one; the server can stream them
 * into a single archive instead, which is both faster and a single "save as" the user can
 * actually finish.
 *
 * The archive endpoint packs a plain copy of the sheet, so it refuses — 400, with a reason —
 * `where`/`order`/`columns`, a format other than CSV, and any transcoding. Carrying those here
 * turned every filtered or selected-column pack into a guaranteed failure, so the URL holds
 * only what packing honours: the path, the archive flag and the volume count.
 */
export function zipExportUrl(scope: ExportScope, parts: number, limit?: number): string {
  const url = exportUrl(scope.path);
  const separator = url.includes("?") ? "&" : "?";
  const extra = new URLSearchParams({ archive: "zip", parts: String(Math.max(1, Math.floor(parts))) });
  // The packer counts volumes with the same limit the list was built from. Leaving it out
  // made the two disagree as soon as a volume could exceed the server default: the dialog
  // showed 10 files, the server computed 50, and the pack was refused with a 422.
  if (limit !== undefined) extra.set("limit", String(Math.max(1, Math.floor(limit))));
  return `${url}${separator}${extra.toString()}`;
}

/**
 * What to tell someone whose pack request the server refused.
 *
 * `archive=zip` answers 400 for anything but a plain UTF-8 CSV copy of the whole sheet,
 * and 422 for a sheet that needs more volumes than `parts` allows. A bare "HTTP 400" leaves
 * the user guessing which condition they tripped, so each status becomes a sentence naming
 * the way out; the server's own `error` field is appended when it sent one.
 */
export function zipFailureText(status: number, serverError?: string | null): string {
  // The server knows why it said no — filters, an encoding it cannot pack, or "需要 50 卷，
  // parts 给的是 49". Guessing from the status code turned that last case into a sentence about
  // formats, which is not what the user did wrong; the shared parser prefers the body and only
  // falls back to a status-shaped sentence for old servers that send none.
  const body = serverError ?? "";
  const parts = refusalParts(status, body);
  if (body.trim() !== "") {
    const sentence = parts.hint ? `${parts.message}——${parts.hint}` : parts.message;
    // A 4xx body explains what the caller did; a 5xx body does not, so the status label stays to
    // say "this is on the server, not on your filter".
    // 5xx bodies are usually English/stack-shaped; the status number adds nothing a reader
    // can act on, and the sentence already says this is on the server, not on the filter.
    return status >= 500
      ? `打包失败：服务端自己出错了（不是你的筛选或列的问题${
          sentence ? `；服务端说：${sentence}` : "，也没有给出可读原因"
        }）——可以先逐卷下载。`
      : `服务端：${sentence}`;
  }
  if (status === 400) {
    return "打包只支持未筛选、未选列、UTF-8 编码的 CSV 整表。请清掉筛选/排序，或逐卷下载。";
  }
  if (status === 422) {
    return "这种格式不能打包下载（只有 CSV 分卷可以），请逐卷下载。";
  }
  return "打包失败：服务端没有给出可读原因——可以先逐卷下载；仍失败就把这句话发给我们。";
}

/**
 * The fallback name for the archive, used only when an older server sends no
 * `Content-Disposition`. It must match what `serve` produces (`{stem}-{N}卷.zip`) or the
 * same export ends up named differently depending on whose rule won.
 */
export function zipExportName(path: string, parts: number): string {
  const base = (path.split("/").pop() ?? "export").replace(/\.[^.]+$/, "");
  return `${base}-${parts}卷.zip`;
}

/**
 * The name a single export gets on disk.
 *
 * Two sources disagree in practice: the server names the file (and knows about encodings),
 * while the local rule has to work when an older server sends no header. Whichever wins,
 * the result must end in exactly one extension — a name like `订单..csv` (observed when the
 * format arrived empty) is a file the user cannot open by double-clicking.
 */
export function exportDownloadName(options: {
  disposition: string | null;
  path: string;
  format: string;
  encoding?: string;
  fromDisposition: (header: string | null) => string | null;
}): string {
  const served = options.fromDisposition(options.disposition);
  const candidate = served ?? exportFileName(options.path, options.format, options.encoding);
  return normaliseDownloadName(candidate, options.format);
}

/** Collapse a trailing dot before the extension and guarantee exactly one extension. */
export function normaliseDownloadName(name: string, format: string): string {
  const trimmed = name.trim().replace(/\.+$/, "");
  const extension = (format || "csv").toLowerCase();
  const withoutExtraDots = trimmed.replace(new RegExp(`\\.{2,}${extension}$`, "i"), `.${extension}`);
  if (withoutExtraDots.toLowerCase().endsWith(`.${extension}`)) return withoutExtraDots;
  // No usable extension: put the one the export actually produced.
  return `${withoutExtraDots.replace(/\.+$/, "")}.${extension}`;
}
