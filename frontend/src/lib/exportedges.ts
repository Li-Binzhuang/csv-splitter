// Exporting is a download: it either works or leaves a file that is not what the user
// wanted. Two cases deserve a sentence *before* the click, both measured against the
// backend rather than guessed:
//
//   * a filter with no matches exports a header-only file (HTTP 200, one line) — not an error;
//   * a big table split by the per-file limit produces that many files.

export const EXPORT_LIMIT = 100_000;

export interface ExportEdgeInput {
  /** Rows the current view would export. `null` when unknown (not yet counted). */
  matched: number | null;
  hasFilter: boolean;
  /** Rows per file for the split export. */
  limit?: number;
}

export interface ExportEdge {
  /** Shown before the click; empty when nothing is unusual. */
  warn: string;
  /** Blocks the split export entirely (nothing would be produced). */
  blocked: string;
}

export function exportEdge(input: ExportEdgeInput): ExportEdge {
  if (input.matched === null) return { warn: "", blocked: "" };
  // One download carries at most `limit` rows. Past that the file is a prefix, and the
  // reader has no way to tell: say it next to the link and point at 分卷导出.
  if (input.matched > EXPORT_LIMIT) {
    return {
      warn: `当前有 ${input.matched.toLocaleString()} 行；单个文件最多 ${EXPORT_LIMIT.toLocaleString()} 行，全部数据可以用「分卷导出」逐卷拿到`,
      blocked: "",
    };
  }
  if (input.matched === 0) {
    return {
      warn: input.hasFilter
        ? "当前筛选没有匹配行：导出的文件只有表头，没有数据。"
        : "这张表没有数据行：导出的文件只有表头。",
      blocked: "没有数据行，分卷导出没有意义",
    };
  }
  return { warn: "", blocked: "" };
}

/** How many files a split export would write, and whether that is worth a warning. */
export function partCount(matched: number | null, limit: number = EXPORT_LIMIT): number {
  if (matched === null || matched <= 0 || limit <= 0) return 0;
  return Math.ceil(matched / limit);
}

export function partWarning(parts: number): string {
  if (parts >= 200) return `会拆成 ${parts.toLocaleString()} 个文件——先确认这些文件都要，或者提高每卷行数。`;
  if (parts >= 20) return `会拆成 ${parts.toLocaleString()} 个文件，下载会花一会儿。`;
  return "";
}
