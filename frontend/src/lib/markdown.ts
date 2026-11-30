// Markdown table for the current window. Values come from /rows; pipes and
// newlines are escaped so one cell never breaks the table.

function cell(value: string): string {
  return (value ?? "")
    .replace(/\\/g, "\\\\")
    .replace(/\|/g, "\\|")
    .replace(/\r?\n/g, "<br>")
    .trim();
}

export function markdownTable(columns: readonly string[], rows: readonly (readonly string[])[]): string {
  const header = `| ${columns.map(cell).join(" | ")} |`;
  const rule = `| ${columns.map(() => "---").join(" | ")} |`;
  const body = rows.map((row) => `| ${columns.map((_, index) => cell(row[index] ?? "")).join(" | ")} |`);
  return [header, rule, ...body].join("\n");
}

export function markdownSummary(rows: number, columns: number): string {
  return `已复制 Markdown 表：${rows} 行 · ${columns} 列`;
}
