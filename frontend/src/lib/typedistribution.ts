// Count columns by their type badge: how many numbers, dates, text, booleans.
// The kinds come from /schema; this only groups and formats them.

import { typeBadge } from "./coltype.ts";

export interface TypeGroup {
  short: string;
  label: string;
  count: number;
  columns: string[];
}

export function typeDistribution(columns: readonly { name: string; kind: string }[]): TypeGroup[] {
  const groups = new Map<string, TypeGroup>();
  for (const column of columns) {
    const badge = typeBadge(column.kind);
    const group = groups.get(badge.short) ?? {
      short: badge.short,
      label: badge.label,
      count: 0,
      columns: [],
    };
    group.count += 1;
    group.columns.push(column.name);
    groups.set(badge.short, group);
  }
  return [...groups.values()];
}

export function distributionText(groups: readonly TypeGroup[]): string {
  return groups.map((group) => `${group.short} (${group.count}): ${group.columns.join(", ")}`).join("\n");
}

export function distributionLabel(columns: number): string {
  return `复制类型分布（${columns} 列）`;
}
