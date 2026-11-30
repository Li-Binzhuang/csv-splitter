// Export the active filter chips as a CSV checklist: one row per clause, with
// the same readable wording the chips show. No backend call.

import { describeClause, parseClause } from "./filterchips.ts";

export function filterCsvName(path: string): string {
  const stem = (path.split("/").pop() ?? "sheet").replace(/\.[^.]+$/, "") || "sheet";
  return `${stem}-filters.csv`;
}

function escape(value: string): string {
  if (/[",\n\r]/.test(value)) return `"${value.replace(/"/g, '""')}"`;
  return value;
}

export function buildFilterCsv(clauses: readonly string[], mode: "all" | "any" = "all"): string {
  const lines = ["序号,列,操作,值,说明"];
  clauses.forEach((clause, index) => {
    const parsed = parseClause(clause);
    lines.push(
      [
        String(index + 1),
        parsed?.column ?? "",
        parsed?.op ?? "",
        parsed?.value ?? "",
        describeClause(clause),
      ]
        .map(escape)
        .join(","),
    );
  });
  lines.push(`组合方式,${mode === "any" ? "任一满足（OR）" : "全部满足（AND）"}`);
  return lines.join("\r\n");
}
