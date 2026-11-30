// Data dictionary: one row per column combining schema kinds with sampled
// counts and top values. Both inputs already came from the backend.

import type { SampledColumn, SchemaColumn } from "./api.ts";

export interface DictionaryEntry {
  name: string;
  kind: string;
  empty: number;
  distinct: number;
  sampled: number;
  tops: string[];
}

export function dictionaryEntries(
  schema: readonly SchemaColumn[],
  sampled: readonly SampledColumn[],
): DictionaryEntry[] {
  return schema.map((column) => {
    const stats = sampled.find((entry) => entry.name === column.name);
    return {
      name: column.name,
      kind: column.kind ?? "text",
      empty: stats?.empty ?? 0,
      distinct: stats?.unique ?? 0,
      sampled: stats?.sampled ?? 0,
      tops: (stats?.top ?? []).slice(0, 3).map(([value]) => value),
    };
  });
}

export function filterDictionary(entries: DictionaryEntry[], query: string): DictionaryEntry[] {
  const term = query.trim().toLowerCase();
  if (!term) return entries;
  return entries.filter(
    (entry) =>
      entry.name.toLowerCase().includes(term) ||
      entry.kind.toLowerCase().includes(term) ||
      entry.tops.some((value) => value.toLowerCase().includes(term)),
  );
}

export function dictionarySummary(entries: DictionaryEntry[]): string {
  const empty = entries.filter((entry) => entry.empty > 0).length;
  return `${entries.length} 列 · ${empty} 列有空值`;
}
