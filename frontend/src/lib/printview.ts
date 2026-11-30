// Print preview text: what the browser will print (the window on screen), never
// a re-query. The grid only holds the rendered window, so the copy says so.

export interface PrintScope {
  path: string;
  where: string;
  order: string;
  visible: number;
}

export function printSummary(scope: PrintScope): string {
  const parts = [`${scope.path}`];
  if (scope.where) parts.push(`筛选 ${scope.where}`);
  if (scope.order) parts.push(`排序 ${scope.order}`);
  parts.push(`当前窗口 ${scope.visible} 行`);
  return parts.join(" · ");
}

/** Rough sheet count for the window, assuming `perPage` rows per printed page. */
export function pageCount(visible: number, perPage = 40): number {
  if (visible <= 0) return 0;
  return Math.ceil(visible / Math.max(1, perPage));
}

export function printTitle(path: string): string {
  const base = path.split("/").pop() ?? path;
  return base === "" ? "csvx" : `csvx · ${base}`;
}

export interface PrintConfig {
  header: string;
  footer: string;
  pageSize: "A4" | "Letter";
  orientation: "portrait" | "landscape";
  rowsPerPage: number;
}

export const PRINT_STORE_V1 = "csvx.print.v1";

export function defaultPrintConfig(path: string): PrintConfig {
  return {
    header: printTitle(path),
    footer: "",
    pageSize: "A4",
    orientation: "landscape",
    rowsPerPage: 40,
  };
}

export function normalizePrintConfig(raw: unknown, path: string): PrintConfig {
  const fallback = defaultPrintConfig(path);
  if (typeof raw !== "object" || raw === null) return fallback;
  const item = raw as Record<string, unknown>;
  const size = item.pageSize === "Letter" ? "Letter" : "A4";
  const orientation = item.orientation === "portrait" ? "portrait" : "landscape";
  const perPage = Number(item.rowsPerPage);
  return {
    header: typeof item.header === "string" ? item.header : fallback.header,
    footer: typeof item.footer === "string" ? item.footer : "",
    pageSize: size,
    orientation,
    rowsPerPage: Number.isFinite(perPage) && perPage >= 10 && perPage <= 200 ? Math.trunc(perPage) : 40,
  };
}

export function pageCountFor(visible: number, config: PrintConfig): number {
  return pageCount(visible, config.rowsPerPage);
}

/** The @page rule that matches the dialog's page size and orientation. */
export function printPageRule(config: PrintConfig): string {
  return `@page { size: ${config.pageSize} ${config.orientation}; margin: 14mm; }`;
}

export function printChrome(config: PrintConfig): { header: string; footer: string } {
  return {
    header: config.header.trim(),
    footer: config.footer.trim(),
  };
}

export type PrintStore = Record<string, PrintConfig>;

export function parsePrintStore(raw: string | null): PrintStore {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== "object" || value === null) return {};
    const out: PrintStore = {};
    for (const [key, entry] of Object.entries(value)) {
      out[key] = normalizePrintConfig(entry, key);
    }
    return out;
  } catch {
    return {};
  }
}
