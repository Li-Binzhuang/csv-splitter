// Column facts for the header menu: everything comes from the `/stats` sample the
// grid already loaded, so opening the menu never triggers another request.

import { compact } from "./statline.ts";

export interface SampledFact {
  name: string;
  unique: number;
  empty: number;
  sampled: number;
  numeric?: { count: number; sum: number; mean: number } | null;
}

export function countLines(fact: SampledFact): string[] {
  const sample = fact.sampled.toLocaleString();
  const lines = [
    `空值 ${fact.empty.toLocaleString()} · 唯一 ${fact.unique.toLocaleString()} · 样本 ${sample} 行`,
  ];
  if (fact.numeric && fact.numeric.count > 0) {
    lines.push(
      `数值 ${fact.numeric.count.toLocaleString()} / ${sample} · 和 ${compact(fact.numeric.sum)} · 均值 ${compact(fact.numeric.mean)}`,
    );
  }
  return lines;
}

export function uniqueShare(fact: SampledFact): number {
  if (fact.sampled <= 0) return 0;
  return Math.min(1, fact.unique / fact.sampled);
}

/** "id 几乎每行唯一" — a one-line hint for text columns. */
export function uniquenessHint(fact: SampledFact): string {
  const share = uniqueShare(fact);
  if (fact.sampled === 0) return "";
  if (share >= 0.99) return `${fact.name} 几乎每行唯一`;
  if (share <= 0.05) return `${fact.name} 取值很少（适合当分组键）`;
  return "";
}

/** Clipboard line for the menu: column, distinct values, sampled rows. */
export function uniqueCopyText(fact: SampledFact): string {
  return `${fact.name}\t${fact.unique}\t${fact.sampled}`;
}

export function uniqueCopyLabel(fact: SampledFact | null): string {
  return fact ? `复制唯一值数（${fact.unique}）` : "复制唯一值数";
}

/** Empty share for one column: name, empties, sample and percentage. */
export function emptyRateCopyText(fact: SampledFact): string {
  const share = fact.sampled > 0 ? `${((fact.empty / fact.sampled) * 100).toFixed(2)}%` : "—";
  return `${fact.name}\t${fact.empty}\t${fact.sampled}\t${share}`;
}

export function emptyRateCopyLabel(fact: SampledFact): string {
  const share = fact.sampled > 0 ? `${((fact.empty / fact.sampled) * 100).toFixed(2)}%` : "—";
  return `复制空值率（${share}）`;
}
