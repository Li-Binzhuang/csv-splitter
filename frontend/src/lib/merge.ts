// File merge/split defaults: derived names that never collide with an input.

export function mergedOutputName(files: readonly string[]): string {
  const first = files[0]?.split("/").pop() ?? "sheet.csv";
  const stem = first.replace(/\.[^.]+$/, "");
  return `${stem}-merged.csv`;
}

export function partitionArchiveName(path: string): string {
  const base = path.split("/").pop() ?? "sheet.csv";
  const stem = base.replace(/\.[^.]+$/, "");
  return `${stem}-parts.tar`;
}

export function defaultMergeSelection(files: readonly string[]): string[] {
  return files.filter((name) => /\.(csv|tsv)$/i.test(name)).slice(0, 3);
}

export function mergeHint(count: number): string {
  return count < 2 ? "至少选择两份表" : `将按表头合并 ${count} 份表`;
}

/** 按块数切分的默认归档名（界面只给三个字段，输出名由输入决定）。 */
export function chunkArchiveName(path: string): string {
  const base = path.split("/").pop() ?? "sheet.csv";
  const stem = base.replace(/\.[^.]+$/, "");
  return `${stem}-split.tar`;
}
