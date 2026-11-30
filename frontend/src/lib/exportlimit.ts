// Export row cap: a short list the user can see, because a 5M-row export that
// silently stops at 100k rows is a surprise waiting to be blamed on the tool.

export const EXPORT_LIMITS = [1_000, 10_000, 100_000] as const;
export const DEFAULT_EXPORT_LIMIT = 100_000;

export function normalizeExportLimit(value: unknown): number {
  const parsed = typeof value === "number" ? value : Number(value);
  return (EXPORT_LIMITS as readonly number[]).includes(parsed) ? parsed : DEFAULT_EXPORT_LIMIT;
}

export function exportLimitLabel(limit: number): string {
  return `最多 ${normalizeExportLimit(limit).toLocaleString()} 行`;
}

/** A one-line warning when the current filter probably exceeds the cap. */
export function capWarning(matched: number | null, limit: number): string {
  if (matched === null || matched <= 0) return "";
  const cap = normalizeExportLimit(limit);
  return matched > cap
    ? `当前匹配 ${matched.toLocaleString()} 行，导出将被截到 ${cap.toLocaleString()} 行`
    : "";
}
