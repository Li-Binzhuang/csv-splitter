// Data-dictionary CSV export: one row per column, straight from the same
// entries the panel shows. No backend call and no data values beyond samples.

import type { DictionaryEntry } from "./dictionary.ts";

export function dictCsvName(path: string): string {
  const stem = (path.split("/").pop() ?? "sheet").replace(/\.[^.]+$/, "") || "sheet";
  return `${stem}-dictionary.csv`;
}

function escape(value: string): string {
  if (/[",\n\r]/.test(value)) return `"${value.replace(/"/g, '""')}"`;
  return value;
}

export function buildDictionaryCsv(entries: readonly DictionaryEntry[], notes: Readonly<Record<string, string>> = {}): string {
  const lines = ["列,类型,空值,去重,采样,常见值,说明"];
  for (const entry of entries) {
    lines.push(
      [entry.name, entry.kind, String(entry.empty), String(entry.distinct), String(entry.sampled), entry.tops.join(" / "), notes[entry.name] ?? ""]
        .map(escape)
        .join(","),
    );
  }
  return lines.join("\r\n");
}
