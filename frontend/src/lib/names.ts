// Named ranges on a sheet: a name the user picks, a rectangle of cells it points
// at, and the rules that keep names usable (unique, no spaces, not a cell
// address). Names live in localStorage only; the file is never touched.

import { columnLetter } from "./grid.ts";

export interface NamedRange {
  name: string;
  /** 0-based inclusive rectangle. */
  startRow: number;
  startCol: number;
  endRow: number;
  endCol: number;
  at: string;
}

/** One list of names per sheet path. */
export type NameStore = Record<string, NamedRange[]>;

export const NAMES_KEY = "csvx.names.v1";
export const NAME_MAX = 20;

/** Trim and collapse spaces; the validator rejects what still cannot be a name. */
export function cleanName(value: string): string {
  return value.trim().replace(/\s+/g, " ").slice(0, NAME_MAX);
}

function cellLabel(row: number, col: number): string {
  return `${columnLetter(col)}${row + 1}`;
}

/** "A1:C5" — a single cell reads as "A1". */
export function rangeLabel(range: Pick<NamedRange, "startRow" | "startCol" | "endRow" | "endCol">): string {
  const top = Math.min(range.startRow, range.endRow);
  const bottom = Math.max(range.startRow, range.endRow);
  const left = Math.min(range.startCol, range.endCol);
  const right = Math.max(range.startCol, range.endCol);
  const first = cellLabel(top, left);
  const last = cellLabel(bottom, right);
  return first === last ? first : `${first}:${last}`;
}

/** Number of cells the name covers, for the manager's hint. */
export function rangeSize(
  range: Pick<NamedRange, "startRow" | "startCol" | "endRow" | "endCol">,
): number {
  const rows = Math.abs(range.endRow - range.startRow) + 1;
  const cols = Math.abs(range.endCol - range.startCol) + 1;
  return rows * cols;
}

/**
 * Why a name cannot be used, in words; empty string means it is fine.
 * `existing` supplies the names already saved on this sheet.
 */
export function validateName(raw: string, existing: readonly NamedRange[]): string {
  const name = cleanName(raw);
  if (name === "") return "名称不能为空";
  if (!/^[A-Za-z_\u4e00-\u9fa5]/.test(name)) return "名称要以字母、下划线或汉字开头";
  if (/[^A-Za-z0-9_\u4e00-\u9fa5]/.test(name)) return "名称只能用字母、数字、下划线或汉字";
  if (/^[A-Za-z]{1,3}[0-9]+$/.test(name)) return "不能使用单元格地址（如 A1）作为名称";
  const folded = name.toLowerCase();
  if (existing.some((entry) => entry.name.toLowerCase() === folded)) return "这个名称已经用过";
  return "";
}

export function findName(names: readonly NamedRange[], name: string): NamedRange | null {
  const folded = cleanName(name).toLowerCase();
  return names.find((entry) => entry.name.toLowerCase() === folded) ?? null;
}

export function namesFor(store: NameStore, path: string): NamedRange[] {
  return store[path] ?? [];
}

/** Replace one sheet's names, dropping the key when the list becomes empty. */
export function withNames(store: NameStore, path: string, names: readonly NamedRange[]): NameStore {
  const next: NameStore = { ...store };
  if (names.length === 0) delete next[path];
  else next[path] = [...names];
  return next;
}

/** Add a name for a rectangle; a taken or invalid name leaves the store alone. */
export function addName(
  store: NameStore,
  path: string,
  raw: string,
  range: Pick<NamedRange, "startRow" | "startCol" | "endRow" | "endCol">,
  at = new Date().toISOString(),
): { store: NameStore; error: string } {
  const names = namesFor(store, path);
  const error = validateName(raw, names);
  if (error) return { store, error };
  const name = cleanName(raw);
  return {
    store: withNames(store, path, [
      ...names,
      {
        name,
        startRow: Math.min(range.startRow, range.endRow),
        startCol: Math.min(range.startCol, range.endCol),
        endRow: Math.max(range.startRow, range.endRow),
        endCol: Math.max(range.startCol, range.endCol),
        at,
      },
    ]),
    error: "",
  };
}

export function removeName(store: NameStore, path: string, name: string): NameStore {
  const folded = cleanName(name).toLowerCase();
  const names = namesFor(store, path).filter((entry) => entry.name.toLowerCase() !== folded);
  return withNames(store, path, names);
}

/** "3 个名称 · 最近 orders" — the manager header. */
export function namesSummary(names: readonly NamedRange[]): string {
  if (names.length === 0) return "还没有名称";
  const latest = names.at(-1)?.name ?? "";
  return `${names.length} 个名称${latest ? ` · 最近「${latest}」` : ""}`;
}

export function parseNameStore(raw: string | null): NameStore {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (!value || typeof value !== "object" || Array.isArray(value)) return {};
    const store: NameStore = {};
    for (const [path, list] of Object.entries(value as Record<string, unknown>)) {
      if (!Array.isArray(list)) continue;
      const names: NamedRange[] = [];
      for (const item of list) {
        const range = parseRange(item);
        if (range && validateName(range.name, names) === "") names.push(range);
      }
      if (names.length > 0) store[path] = names;
    }
    return store;
  } catch {
    return {};
  }
}

function parseRange(value: unknown): NamedRange | null {
  if (!value || typeof value !== "object") return null;
  const entry = value as Record<string, unknown>;
  const name = typeof entry.name === "string" ? entry.name : "";
  const at = typeof entry.at === "string" ? entry.at : "";
  const fields = ["startRow", "startCol", "endRow", "endCol"] as const;
  const numbers: Record<string, number> = {};
  for (const field of fields) {
    const number = entry[field];
    if (typeof number !== "number" || !Number.isInteger(number) || number < 0) return null;
    numbers[field] = number;
  }
  if (name === "") return null;
  return {
    name,
    at,
    startRow: numbers.startRow,
    startCol: numbers.startCol,
    endRow: numbers.endRow,
    endCol: numbers.endCol,
  };
}

export function loadNameStore(): NameStore {
  try {
    return parseNameStore(globalThis.localStorage?.getItem(NAMES_KEY) ?? null);
  } catch {
    return {};
  }
}

export function saveNameStore(store: NameStore): void {
  try {
    globalThis.localStorage?.setItem(NAMES_KEY, JSON.stringify(store));
  } catch {
    // A blocked/full storage must not break the grid.
  }
}
