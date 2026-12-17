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

/** 后端口令真正接受的压缩格式；界面按这个顺序列出，不多不少。 */
export const SPLIT_FORMATS = ["none", "gz", "zst", "bz2", "xz", "zip"] as const;
export type SplitFormat = (typeof SPLIT_FORMATS)[number];

/**
 * 输出归档名：用户改过就用改过的，留空才回到按输入推导的默认名。
 * 返回前去掉首尾空白——粘贴进来的空格会让 `/split` 在那个目录写文件。
 */
/** 「每卷不超过 X MB」换算成后端要的字节数；小数只到 0.1 MB，避免用户看到 6.999… MB。 */
export function splitSizeBytes(mb: number): number {
  const safe = Number.isFinite(mb) && mb > 0 ? Math.max(0.1, mb) : 1;
  return Math.round(safe * 1024 * 1024);
}

export function splitArchiveTarget(typed: string, path: string): string {
  const name = typed.trim();
  return name.length > 0 ? name : chunkArchiveName(path);
}
