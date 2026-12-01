// Remember the last operator per column so the next filter starts where the
// user left off. Unknown/invalid remembered operators fall back to the kind's
// first operator.

export const FILTER_OP_KEY = "csvx.filterop.v1";

export type FilterOpStore = Record<string, string>;

export function parseFilterOps(raw: string | null): FilterOpStore {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== "object" || value === null) return {};
    const out: FilterOpStore = {};
    for (const [column, op] of Object.entries(value)) {
      if (typeof op === "string" && op !== "") out[column] = op;
    }
    return out;
  } catch {
    return {};
  }
}

export function rememberOp(store: FilterOpStore, column: string, op: string): FilterOpStore {
  return { ...store, [column]: op };
}

export function opForColumn(
  store: FilterOpStore,
  column: string,
  allowed: readonly string[],
): string {
  const remembered = store[column];
  if (remembered !== undefined && allowed.includes(remembered)) return remembered;
  return allowed[0] ?? "=";
}

export function rememberedCount(store: FilterOpStore): number {
  return Object.keys(store).length;
}

export function opSummary(store: FilterOpStore): string {
  return `已记住 ${rememberedCount(store)} 列筛选操作`;
}
