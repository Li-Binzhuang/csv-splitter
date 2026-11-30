// `/schema` reports each column's `kind` (number/date/text/empty/mixed). The table
// shows it as a badge and lets the user toggle a whole kind at once.

import type { SchemaColumn } from "./api";

export const KINDS = ["number", "date", "text", "empty", "mixed"] as const;
export type Kind = (typeof KINDS)[number];

/** Unknown or missing kinds render as "text" — the least surprising default. */
export function normalizeKind(kind: string | undefined): Kind {
  const value = (kind ?? "").trim().toLowerCase();
  return (KINDS as readonly string[]).includes(value) ? (value as Kind) : "text";
}

export function kindOf(schema: SchemaColumn[] | null | undefined, name: string): Kind {
  const column = schema?.find((entry) => entry.name === name);
  return normalizeKind(column?.kind);
}

export interface KindCount {
  kind: Kind;
  count: number;
}

/** Counts per kind, in a stable order, skipping kinds with no columns. */
export function kindCounts(schema: SchemaColumn[] | null | undefined): KindCount[] {
  const counts = new Map<Kind, number>();
  for (const column of schema ?? []) {
    const kind = normalizeKind(column.kind);
    counts.set(kind, (counts.get(kind) ?? 0) + 1);
  }
  return KINDS.filter((kind) => counts.has(kind)).map((kind) => ({
    kind,
    count: counts.get(kind) ?? 0,
  }));
}

/** Hide every column of one kind; keeps at least one column visible. */
export function toggleKind(
  schema: SchemaColumn[] | null | undefined,
  all: string[],
  hidden: string[],
  kind: Kind,
): string[] {
  const members = (schema ?? [])
    .filter((column) => normalizeKind(column.kind) === kind)
    .map((column) => column.name);
  if (members.length === 0) return hidden;
  const hiding = members.every((name) => hidden.includes(name));
  const next = hiding
    ? hidden.filter((name) => !members.includes(name))
    : [...hidden, ...members.filter((name) => !hidden.includes(name))];
  return next.length >= all.length ? hidden : next;
}
