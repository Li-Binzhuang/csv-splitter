// Export filename for saved filter sets: sheet base + ISO date, filesystem safe.

export function sheetBase(path: string): string {
  const leaf = path.split(/[\\/]/).pop() ?? path;
  return leaf.replace(/\.csv$/i, "") || "sheet";
}

export function favExportFilename(path: string, now: Date = new Date()): string {
  const date = now.toISOString().slice(0, 10);
  const base = sheetBase(path).replace(/[^\w.-]+/g, "_");
  return `csvx-filters-${base}-${date}.json`;
}

export function hasFavExportName(name: string): boolean {
  return name.endsWith(".json") && name.startsWith("csvx-filters-");
}
