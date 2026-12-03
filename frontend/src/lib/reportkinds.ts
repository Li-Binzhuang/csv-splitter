// 报表面板 used to open with a free-text box labelled "spec" and an example
// `summary / columns,b / quality` — a syntax nobody should have to learn. The four
// sections below take no arguments, so they are one click each; the ones that need
// arguments (groups / chart / compare / datecounts) stay in the advanced box.

export interface ReportKind {
  /** The section name the backend accepts. */
  id: string;
  /** What the button says. */
  label: string;
  /** One line under the buttons, so the choice is not a guess. */
  hint: string;
}

/** Verified against `/report?specText=…`: these four answer 200 with no arguments. */
export const REPORT_KINDS: readonly ReportKind[] = [
  { id: "summary", label: "概览", hint: "行数、列数、文件大小" },
  { id: "columns", label: "列说明", hint: "每列的类型、空值数、唯一值数" },
  { id: "quality", label: "质量检查", hint: "空值、重复、可疑格式" },
  { id: "rows", label: "行数明细", hint: "整表行数与逐列的行统计" },
];

export function reportSpec(kind: ReportKind): string {
  return kind.id;
}
