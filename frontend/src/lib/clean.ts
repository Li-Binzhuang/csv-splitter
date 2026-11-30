// Data-cleaning helpers: derived filenames and defaults. Actual reshaping and
// deduplication happen on the backend (/edit split-column, /dedupe).

export function dedupeOutputName(path: string): string {
  const base = path.split("/").pop() ?? "sheet.csv";
  const stem = base.replace(/\.[^.]+$/, "");
  return `${stem}.deduped.csv`;
}

export function defaultDedupeKeys(columns: readonly string[]): string[] {
  return columns.length <= 6 ? [...columns] : [];
}

export function splitNameHints(column: string): string {
  const base = column.trim() || "column";
  return `${base}_1, ${base}_2`;
}
