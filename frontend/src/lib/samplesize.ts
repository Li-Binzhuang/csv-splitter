// What the overview is looking at: exact counts or a sample, and how many rows.
// The numbers come from /stats or /analyze; this only formats them.

export function samplingText(total: number, sampled: number, exact: boolean): string {
  const rows = `${total.toLocaleString()} 行`;
  if (exact) return `${rows} · 精确扫描全部行`;
  return `${rows} · 采样 ${sampled.toLocaleString()} 行 · 采样视图`;
}

export function samplingCopyText(total: number, sampled: number, exact: boolean): string {
  return `${total}\t${sampled}\t${exact ? "exact" : "sampled"}`;
}

export function samplingLabel(exact: boolean): string {
  return exact ? "复制规模（精确）" : "复制规模（采样）";
}
