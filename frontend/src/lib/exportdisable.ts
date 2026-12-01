// Export gating: a download is only offered when at least one column is picked.
// The dialog renders a reason instead of a dead link.

export function canExport(picked: readonly string[]): boolean {
  return picked.length > 0;
}

export function exportDisabledReason(all: readonly string[], picked: readonly string[]): string {
  if (all.length === 0) return "这张表没有可导出的列";
  if (picked.length === 0) return "至少勾选一列才能导出";
  return "";
}

export function disabledExportCount(picked: readonly string[]): number {
  return canExport(picked) ? 0 : 1;
}
