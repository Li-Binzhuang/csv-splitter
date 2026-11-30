// The filtered-export button: one URL that carries exactly the filter and order
// on screen, plus a sentence describing what the file will contain.

import { exportUrl } from "./api.ts";
import { describeClause } from "./filterchips.ts";

export interface ExportScope {
  path: string;
  where: string;
  order: string;
}

export const EXPORT_LIMIT = 100_000;

export function filteredExportUrl(
  scope: ExportScope,
  format?: "csv" | "xlsx" | "json" | "ndjson",
  columns?: string,
): string {
  return exportUrl(scope.path, {
    where: scope.where || undefined,
    order: scope.order || undefined,
    columns: columns || undefined,
    limit: EXPORT_LIMIT,
    format,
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
export function exportCaption(scope: ExportScope): string {
  const parts: string[] = [];
  const where = scope.where
    .split("|")
    .map((clause) => clause.trim())
    .filter(Boolean)
    .map(describeClause);
  if (where.length > 0) parts.push(`筛选：${where.join(" 且 ")}`);
  if (scope.order.trim() !== "") parts.push(`排序：${describeOrder(scope.order)}`);
  parts.push(`最多 ${EXPORT_LIMIT.toLocaleString()} 行`);
  return parts.join("；");
}

export function hasFilter(scope: ExportScope): boolean {
  return scope.where.trim() !== "" || scope.order.trim() !== "";
}
