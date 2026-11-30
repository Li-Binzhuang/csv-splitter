// Report sections as checkboxes. The builder writes the same comma-lines spec the
// `report` command parses; nobody types a spec by hand.

export interface ReportSection {
  id: string;
  label: string;
  /** Column/file argument the section needs, when any. */
  arg: "none" | "columns" | "column" | "number" | "file";
}

export const REPORT_SECTIONS: ReportSection[] = [
  { id: "summary", label: "概览（行数/列数/空值）", arg: "none" },
  { id: "columns", label: "逐列统计", arg: "columns" },
  { id: "quality", label: "数据质量（重复/空值）", arg: "none" },
  { id: "rows", label: "样例行", arg: "number" },
  { id: "groups", label: "分组小计", arg: "column" },
  { id: "datecounts", label: "日期分布", arg: "column" },
  { id: "chart", label: "柱状图", arg: "column" },
  { id: "compare", label: "与另一表对比", arg: "file" },
];

export interface SectionChoice {
  id: string;
  argument: string;
}

/** Which sections are selected, in spec order, with their argument. */
export function selectedSections(
  choices: Record<string, string | undefined>,
): SectionChoice[] {
  return REPORT_SECTIONS.filter((section) => choices[section.id] !== undefined).map(
    (section) => ({ id: section.id, argument: (choices[section.id] ?? "").trim() }),
  );
}

export function buildSpecText(title: string, choices: SectionChoice[]): string {
  const lines: string[] = [];
  if (title.trim() !== "") lines.push(`title,${title.trim()}`);
  for (const choice of choices) {
    lines.push(choice.argument === "" ? choice.id : `${choice.id},${choice.argument}`);
  }
  return lines.join("\n");
}

/** "summary · columns · quality" — the dialog's one-line preview. */
export function specBrief(choices: SectionChoice[]): string {
  return choices.length === 0 ? "no sections selected" : choices.map((choice) => choice.id).join(" · ");
}

export function toggleSection(
  choices: Record<string, string | undefined>,
  section: ReportSection,
): Record<string, string | undefined> {
  const next = { ...choices };
  if (next[section.id] !== undefined) delete next[section.id];
  else next[section.id] = "";
  return next;
}
