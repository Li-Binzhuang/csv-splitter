// Conversion form: the target format decides the filename and the `/export`
// query; the browser downloads the bytes the backend produces, nothing here
// re-encodes a file.

export type ConvertFormat = "csv" | "xlsx" | "json" | "ndjson";

export interface FormatInfo {
  id: ConvertFormat;
  label: string;
  extension: string;
  /** Short "what you get" line; the dialog shows it under the dropdown. */
  hint: string;
}

export const CONVERT_FORMATS: FormatInfo[] = [
  { id: "csv", label: "CSV", extension: ".csv", hint: "逗号分隔的原始表格" },
  { id: "xlsx", label: "xlsx 工作簿", extension: ".xlsx", hint: "后端工作簿写入器生成" },
  { id: "json", label: "JSON 数组", extension: ".json", hint: "每行一个对象，列名为键" },
  { id: "ndjson", label: "NDJSON", extension: ".ndjson", hint: "逐行 JSON，便于流式处理" },
];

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
