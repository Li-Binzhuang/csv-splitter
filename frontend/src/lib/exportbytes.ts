// Does this download hand over the source bytes, or values the app recomputed?
//
// The difference is invisible until it matters: a CSV copied byte-for-byte keeps `182.90`,
// while the same table pushed through the engine comes back `182.9`. A stale empty journal
// once did exactly that to a sheet nobody had edited, and the user had no way to tell which
// kind of file they had just received. Say it in the notice.

export type ExportFormat = "csv" | "tsv" | "xlsx" | "json" | "ndjson";

export interface ExportByteFacts {
  /** Applied journalled edits, i.e. `journal.count`. */
  edits: number;
  /** The screen's filter clause; empty when nothing is filtered. */
  where?: string;
  /** The screen's order clause; empty when the rows are unsorted. */
  order?: string;
  /** Non-csv formats are always rendered by the engine, never copied. */
  format?: ExportFormat;
  /** A column subset re-renders the rows even when nothing else changed. */
  columns?: string;
  /**
   * A file the app produces rather than exports: a report rendered by the backend,
   * or a chart PNG drawn in the browser. It can never be the source bytes.
   */
  generated?: string;
  /** Row cap the exporter will apply. `0`/absent means no cap. */
  limit?: number;
  /** Rows the table actually holds, when the screen knows; `null` when it does not. */
  total?: number | null;
}

/**
 * One sentence about where the bytes came from. Exactly one of three things is true, and
 * the caller must not blur them: the file is a copy, the file is the sheet with edits
 * applied, or the file was rebuilt from the current view.
 */
function capOf(value: number | undefined): number {
  if (typeof value !== "number" || !Number.isFinite(value) || value <= 0) return 0;
  return Math.floor(value);
}

export function exportByteNote(facts: ExportByteFacts): string {
  const edits = Number.isFinite(facts.edits) && facts.edits > 0 ? Math.floor(facts.edits) : 0;
  const generated = (facts.generated ?? "").trim();
  if (generated) {
    return `这是按当前数据生成的${generated}，不是源文件的原字节；${
      edits > 0 ? `${edits} 处编辑已应用` : "未被编辑的值按原样写出"
    }。`;
  }
  if (edits > 0) {
    return `按编辑后的值导出：${edits} 处编辑已应用（源文件不动）。`;
  }
  const format = facts.format;
  if (format && format !== "csv") {
    return `这个文件是转换成 ${format} 重新生成的，不是源文件的原字节；未被编辑的值按原样写出。`;
  }
  const filtered = [facts.where, facts.order, facts.columns].some(
    (part) => (part ?? "").trim() !== "",
  );
  if (filtered) {
    return "按当前视图重新生成（筛选/排序/列选择在导出时生效），不是源文件的原字节；未被编辑的值按原样写出。";
  }
  const limit = capOf(facts.limit);
  const total =
    typeof facts.total === "number" && Number.isFinite(facts.total) && facts.total >= 0
      ? Math.floor(facts.total)
      : null;
  // A cap on a plain copy is the one case where "the source file's bytes" is true
  // of the rows and false of the file: a 5M-row sheet capped at 100k is a prefix,
  // not the whole thing. Say which one the user just got.
  if (limit > 0 && (total === null || total > limit)) {
    const scope = total === null ? "" : `表共 ${total.toLocaleString()} 行，`;
    return `按原字节写出前 ${limit.toLocaleString()} 行：${scope}这些行与源文件逐字节相同，但文件不完整（到上限就停了）。`;
  }
  return "按原字节导出：没有编辑、筛选或排序，内容与源文件逐字节相同。";
}

/** The download notice plus the byte sentence, in one line the notice bar can show. */
export function exportNotice(download: string, bytes: string): string {
  const head = download.trim();
  const tail = bytes.trim();
  if (!head) return tail;
  if (!tail) return head;
  return `${head} ${tail}`;
}
