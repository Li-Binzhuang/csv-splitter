// One place decides what a capped export is allowed to do. The file-export paths all
// come through DataTable.runExport, so the refusal wording and the explicit partial
// action live here instead of being re-typed at each button.
export interface CappedExportRefusal {
  message: string;
  /** The label on the only action that may write the capped prefix. */
  actionLabel: string;
  /** The second, equally clickable way out: open the volume-export dialog. */
  secondaryLabel: string;
}

export function cappedExportRefusal(
  rows: number | null,
  limit: number,
): CappedExportRefusal | null {
  if (rows === null || rows <= limit) return null;
  const total = rows.toLocaleString("en-US");
  const cap = limit.toLocaleString("en-US");
  return {
    message:
      `当前结果 ${total} 行，超过单个文件上限 ${cap} 行。` +
      `要全部数据，请用「文件 → 分卷导出」；或者只导出前 ${cap} 行。`,
    actionLabel: `只导出前 ${cap} 行`,
    secondaryLabel: "改用分卷导出",
  };
}
