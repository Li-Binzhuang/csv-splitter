import { refusalParts } from "./refusal.ts";
// Conversion form: the target format decides the filename and the `/export`
// query; the browser downloads the bytes the backend produces, nothing here
// re-encodes a file.

export type ConvertFormat = "csv" | "xlsx" | "json" | "ndjson";

export interface FormatInfo {
  id: ConvertFormat;
  label: string;
  extension: string;
  /** Short "转换后得到什么" line; the dialog shows it under the dropdown. */
  hint: string;
}

export const CONVERT_FORMATS: FormatInfo[] = [
  { id: "csv", label: "CSV", extension: ".csv", hint: "逗号分隔的原始表格" },
  { id: "xlsx", label: "xlsx 工作簿", extension: ".xlsx", hint: "后端工作簿写入器生成" },
  { id: "json", label: "JSON 数组", extension: ".json", hint: "每行一个对象，列名为键" },
  { id: "ndjson", label: "NDJSON", extension: ".ndjson", hint: "逐行 JSON，便于流式处理" },
];

/**
 * True for formats the backend builds row by row in memory (json, ndjson, xlsx).
 *
 * Those go through the SQL path, which clamps at 100,000 rows; CSV is a byte copy and
 * streams the whole file, so applying the same cap to it would have truncated a download
 * that used to be complete.
 */
export function materialisesRows(id: string): boolean {
  return id === "xlsx" || id === "json" || id === "ndjson";
}

export function formatInfo(id: string): FormatInfo | null {
  return CONVERT_FORMATS.find((entry) => entry.id === id) ?? null;
}

/** `orders.csv` + xlsx -> `orders.xlsx`; a query suffix never leaks into the name. */
export function convertName(path: string, format: ConvertFormat): string {
  const base = path.split("/").pop() ?? path;
  const stem = base.replace(/\.(csv|tsv|txt|xlsx|xls|json|ndjson)$/i, "");
  const info = formatInfo(format);
  return `${stem || "export"}${info?.extension ?? `.${format}`}`;
}

/** A positive row limit, or undefined for "all rows". */
export function rowLimit(text: string): number | undefined {
  const trimmed = text.trim();
  if (trimmed === "") return undefined;
  const parsed = Number(trimmed);
  if (!Number.isFinite(parsed) || parsed <= 0) return undefined;
  return Math.min(1_000_000, Math.trunc(parsed));
}

/**
 * What to say when the conversion request is refused.
 *
 * The dialog used to append the raw body after "HTTP 400", which put JSON in front of the reader.
 * The sentence belongs to `refusalParts`; this wrapper only adds the prefix the dialog uses.
 */
export function convertRefusal(status: number, body: string): string {
  const { message, hint } = refusalParts(status, body);
  return `生成失败：${message}${hint ? `——${hint}` : ""}`;
}
