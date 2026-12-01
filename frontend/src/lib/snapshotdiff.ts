// Two saved snapshots of the same sheet: the rows each filter matched, kept as
// row fingerprints (cells joined) because a filtered page carries no row ids.
// Pure comparison logic lives here; the dialog only fetches and renders.

export interface SnapshotSide {
  /** Filter the snapshot was taken with ("" = whole sheet). */
  where: string;
  /** Sort order the snapshot was taken with. */
  order: string;
  /** Row fingerprints in page order, duplicates kept. */
  rows: string[];
  /** Matched rows the backend reported; may exceed the sampled page. */
  total: number;
  /** ISO timestamp. */
  at: string;
}

export interface SnapshotPair {
  a: SnapshotSide | null;
  b: SnapshotSide | null;
}

export interface SnapshotDiff {
  /** Fingerprints that only snapshot A holds (extra occurrences). */
  onlyA: string[];
  /** Fingerprints that only snapshot B holds (extra occurrences). */
  onlyB: string[];
  /** Rows both snapshots hold, counted by multiplicity. */
  common: number;
  /** |A △ B| for multisets: onlyA + onlyB. */
  symmetric: number;
  /** Distinct fingerprints across both snapshots. */
  union: number;
}

export const SNAPSHOT_KEY = "csvx.snapshots.v2";
export const SNAPSHOT_SAMPLE = 1000;

/** Cells joined by a separator no CSV field can contain in practice. */
export function fingerprint(cells: readonly string[]): string {
  return cells.join("\u0001");
}

function countRows(rows: readonly string[]): Map<string, number> {
  const counts = new Map<string, number>();
  for (const row of rows) counts.set(row, (counts.get(row) ?? 0) + 1);
  return counts;
}

/** Multiset difference: rows of `a` that `b` does not cover, by multiplicity. */
function excess(rows: readonly string[], other: Map<string, number>): string[] {
  const seen = new Map<string, number>();
  const extra: string[] = [];
  for (const row of rows) {
    const used = seen.get(row) ?? 0;
    seen.set(row, used + 1);
    if (used >= (other.get(row) ?? 0)) extra.push(row);
  }
  return extra;
}

/**
 * Compare two snapshots. `symmetric` is exactly |A △ B|: every row the other
 * side does not also hold, so it always equals onlyA.length + onlyB.length.
 */
export function diffSnapshots(a: SnapshotSide, b: SnapshotSide): SnapshotDiff {
  const countsA = countRows(a.rows);
  const countsB = countRows(b.rows);
  let common = 0;
  for (const [row, count] of countsA) common += Math.min(count, countsB.get(row) ?? 0);
  const onlyA = excess(a.rows, countsB);
  const onlyB = excess(b.rows, countsA);
  const union = new Set([...a.rows, ...b.rows]).size;
  return { onlyA, onlyB, common, symmetric: onlyA.length + onlyB.length, union };
}

/** "A 800 行 · B 800 行 · 共同 760 · 仅 A 40 · 仅 B 40 · 差异 80". */
export function diffHeadline(a: SnapshotSide, b: SnapshotSide, diff: SnapshotDiff): string {
  return [
    `A ${a.rows.length} 行`,
    `B ${b.rows.length} 行`,
    `共同 ${diff.common}`,
    `仅 A ${diff.onlyA.length}`,
    `仅 B ${diff.onlyB.length}`,
    `差异 ${diff.symmetric}`,
  ].join(" · ");
}

/** One differing row per side, A first, for the list in the dialog. */
export function diffRows(diff: SnapshotDiff, limit = 20): { side: "a" | "b"; row: string }[] {
  const rows: { side: "a" | "b"; row: string }[] = [];
  for (const row of diff.onlyA.slice(0, limit)) rows.push({ side: "a", row });
  const room = Math.max(0, limit - rows.length);
  for (const row of diff.onlyB.slice(0, room)) rows.push({ side: "b", row });
  return rows;
}

/** A fingerprint turned back into readable cells, trimmed for the list. */
export function rowPreview(fingerprintValue: string, maxCells = 4, maxChars = 90): string {
  const cells = fingerprintValue.split("\u0001");
  const shown = cells.slice(0, maxCells).join(" · ");
  const suffix = cells.length > maxCells ? ` · …(+${cells.length - maxCells})` : "";
  const text = `${shown}${suffix}`;
  return text.length <= maxChars ? text : `${text.slice(0, maxChars - 1)}…`;
}

export function sameSnapshot(a: SnapshotSide | null, b: SnapshotSide | null): boolean {
  return Boolean(a && b && a.where === b.where && a.order === b.order && a.rows.join("\u0002") === b.rows.join("\u0002"));
}

/** Snapshot label: the filter in the user's words, never as typed syntax. */
export function snapshotLabel(side: SnapshotSide | null): string {
  if (!side) return "（未保存）";
  const filter = side.where.trim() === "" ? "全部行" : "已筛选";
  const sorted = side.order.trim() === "" ? "原始顺序" : "已排序";
  return `${filter} · ${sorted} · ${side.rows.length} 行`;
}

export type SnapshotStore = Record<string, SnapshotPair>;

export function pairFor(store: SnapshotStore, path: string): SnapshotPair {
  return store[path] ?? { a: null, b: null };
}

export function putSide(
  store: SnapshotStore,
  path: string,
  side: "a" | "b",
  snapshot: SnapshotSide,
): SnapshotStore {
  const pair = pairFor(store, path);
  return { ...store, [path]: { ...pair, [side]: snapshot } };
}

export function swapPair(store: SnapshotStore, path: string): SnapshotStore {
  const pair = pairFor(store, path);
  return { ...store, [path]: { a: pair.b, b: pair.a } };
}

export function clearPair(store: SnapshotStore, path: string): SnapshotStore {
  const next = { ...store };
  delete next[path];
  return next;
}

export function parseSnapshots(raw: string | null): SnapshotStore {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (!value || typeof value !== "object" || Array.isArray(value)) return {};
    const store: SnapshotStore = {};
    for (const [path, pair] of Object.entries(value as Record<string, unknown>)) {
      if (!pair || typeof pair !== "object") continue;
      const entry = pair as Record<string, unknown>;
      const a = parseSide(entry.a);
      const b = parseSide(entry.b);
      if (a || b) store[path] = { a, b };
    }
    return store;
  } catch {
    return {};
  }
}

function parseSide(value: unknown): SnapshotSide | null {
  if (!value || typeof value !== "object") return null;
  const side = value as Record<string, unknown>;
  const rows = Array.isArray(side.rows) ? side.rows.filter((row): row is string => typeof row === "string") : null;
  if (!rows) return null;
  return {
    where: typeof side.where === "string" ? side.where : "",
    order: typeof side.order === "string" ? side.order : "",
    rows,
    total: typeof side.total === "number" && Number.isFinite(side.total) ? side.total : rows.length,
    at: typeof side.at === "string" ? side.at : "",
  };
}

export function loadSnapshots(): SnapshotStore {
  try {
    return parseSnapshots(globalThis.localStorage?.getItem(SNAPSHOT_KEY) ?? null);
  } catch {
    return {};
  }
}

export function saveSnapshots(store: SnapshotStore): void {
  try {
    globalThis.localStorage?.setItem(SNAPSHOT_KEY, JSON.stringify(store));
  } catch {
    // A blocked/full storage must not break the comparison.
  }
}
