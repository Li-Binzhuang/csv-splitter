// Data-quality summary built only from backend facts: /analyze gives empty and
// mixed-type counts, /validate gives rule violation counts. The score below is
// presentation arithmetic over those numbers, not a re-scan of the file.

export interface QualityInput {
  rows: number;
  emptyCells: number;
  mixedColumns: number;
  duplicateValues: number;
}

export interface QualitySummary {
  score: number;
  grade: string;
}

export function qualityScore(input: QualityInput): QualitySummary {
  if (input.rows <= 0) return { score: 0, grade: "无数据" };
  const emptyPenalty = Math.min(40, (input.emptyCells / Math.max(1, input.emptyCells + input.rows)) * 80);
  const mixedPenalty = Math.min(20, input.mixedColumns * 5);
  const duplicatePenalty = Math.min(40, (input.duplicateValues / Math.max(1, input.rows)) * 100);
  const score = Math.max(0, Math.round(100 - emptyPenalty - mixedPenalty - duplicatePenalty));
  return { score, grade: score >= 90 ? "优" : score >= 70 ? "良" : score >= 50 ? "需改进" : "差" };
}

export function qualityChecks(columns: readonly string[]): string {
  return columns.map((column) => `${column}:unique;${column}:not-empty`).join(";");
}

export function validateCounts(
  counts: readonly { rule: string; count: number }[],
): { unique: number; empty: number } {
  let unique = 0;
  let empty = 0;
  for (const entry of counts) {
    if (entry.rule.includes("unique")) unique += entry.count;
    if (entry.rule.includes("not-empty")) empty += entry.count;
  }
  return { unique, empty };
}

export function qualityBrief(input: QualityInput): string {
  return `${input.emptyCells} 空值 · ${input.mixedColumns} 混类型列 · ${input.duplicateValues} 重复值`;
}
