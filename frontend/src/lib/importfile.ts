// Import defaults: append a compatible CSV to the current sheet through /concat,
// written to a derived file. The source and the original stay untouched.

export function importOutputName(path: string): string {
  const base = path.split("/").pop() ?? "sheet.csv";
  const stem = base.replace(/^\.+/, "").replace(/\.[^.]+$/, "") || "sheet";
  return `${stem}-imported.csv`;
}

export function headerCheck(
  target: readonly string[],
  source: readonly string[],
): { ok: boolean; missing: string[]; extra: string[] } {
  const missing = target.filter((name) => !source.includes(name));
  const extra = source.filter((name) => !target.includes(name));
  return { ok: missing.length === 0 && extra.length === 0, missing, extra };
}

export function importHint(target: readonly string[], source: readonly string[]): string {
  if (source.length === 0) return "选择一份要导入的 CSV";
  const check = headerCheck(target, source);
  if (check.ok) return "表头一致，可按行追加";
  if (check.missing.length > 0) return `源表缺少列：${check.missing.join("、")}`;
  return `源表多出列：${check.extra.join("、")}`;
}

export function importSummary(before: number, added: number, after: number): string {
  return `导入前 ${before} 行 + 源表 ${added} 行 → ${after} 行`;
}
