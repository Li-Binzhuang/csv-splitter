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

// --- 每卷行数：分卷对话框自己的上限 -------------------------------------------
// The single-file cap above is a reading limit (one CSV in one tab). A volume is a file
// the user saves deliberately, so the question is "how many files do I want", not "how
// much text can the browser show". The server accepts up to 500,000 rows a volume.

export const PART_LIMITS = [100_000, 200_000, 500_000] as const;
export const DEFAULT_PART_LIMIT = 100_000;

export function normalizePartLimit(value: unknown): number {
  const parsed = typeof value === "number" ? value : Number(value);
  return (PART_LIMITS as readonly number[]).includes(parsed) ? parsed : DEFAULT_PART_LIMIT;
}

export function partLimitLabel(limit: number): string {
  return `每卷 ${normalizePartLimit(limit).toLocaleString()} 行`;
}

/**
 * The whitelist for anything that ends up in an `export?limit=` URL.
 *
 * Both dialogs write that one parameter, and a value one dialog offers is legal for the
 * other; normalising against only one list would silently rewrite the other's choice
 * (a 500,000-row volume became 100,000 rows in the link the user clicked).
 */
export function normalizeExportLimitAny(value: unknown): number {
  const parsed = typeof value === "number" ? value : Number(value);
  if ((EXPORT_LIMITS as readonly number[]).includes(parsed)) return parsed;
  if ((PART_LIMITS as readonly number[]).includes(parsed)) return parsed;
  return DEFAULT_EXPORT_LIMIT;
}
