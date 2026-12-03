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

import { DEFAULT_EXPORT_LIMIT, normalizeExportLimit } from "./exportlimit.ts";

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
    limit: normalizeExportLimit(limit),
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

/** "筛选：city 等于 Puebla；排序：amount 降序；最多 100,000 行" */
export function exportCaption(scope: ExportScope, limit: number = EXPORT_LIMIT): string {
  const parts: string[] = [];
  const where = scope.where
    .split("|")
    .map((clause) => clause.trim())
    .filter(Boolean)
    .map(describeClause);
  if (where.length > 0) parts.push(`筛选：${where.join(" 且 ")}`);
  if (scope.order.trim() !== "") parts.push(`排序：${describeOrder(scope.order)}`);
  parts.push(`最多 ${normalizeExportLimit(limit).toLocaleString()} 行`);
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
 */
export function zipExportUrl(
  scope: ExportScope,
  parts: number,
  encoding?: string,
): string {
  const clause = modeParam(scope.where, scope.mode ?? "all");
  const url = exportUrl(scope.path, {
    ...clause,
    order: scope.order || undefined,
  });
  const separator = url.includes("?") ? "&" : "?";
  const extra = new URLSearchParams({ archive: "zip", parts: String(Math.max(1, Math.floor(parts))) });
  if (encoding && encoding !== "utf-8") extra.set("encoding", encoding);
  return `${url}${separator}${extra.toString()}`;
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
  const extension = format && format !== "csv" ? format : "csv";
  const withoutExtraDots = trimmed.replace(new RegExp(`\\.{2,}${extension}$`, "i"), `.${extension}`);
  if (withoutExtraDots.toLowerCase().endsWith(`.${extension.toLowerCase()}`)) return withoutExtraDots;
  // No usable extension: put the one the export actually produced.
  return `${withoutExtraDots.replace(/\.+$/, "")}.${extension}`;
}
