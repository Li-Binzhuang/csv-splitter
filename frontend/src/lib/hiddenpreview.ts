// Preview before restoring hidden columns: show exactly which names come back.

export interface HiddenPreview {
  names: string[];
  count: number;
}

export function hiddenPreview(hidden: readonly string[]): HiddenPreview {
  return { names: [...hidden], count: hidden.length };
}

export function previewSummary(preview: HiddenPreview): string {
  return preview.count === 0 ? "没有隐藏列" : `将恢复 ${preview.count} 列`;
}

export function restoreAllLabel(preview: HiddenPreview): string {
  return `恢复全部（${preview.count} 列）`;
}
