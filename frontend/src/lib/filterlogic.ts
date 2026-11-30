// All-must-match vs any-match: the backend already joins `where` with AND and
// `whereAny` with OR. This only chooses which parameter carries the clauses.

export type FilterMode = "all" | "any";

export function modeLabel(mode: FilterMode): string {
  return mode === "any" ? "任一满足" : "全部满足";
}

export function nextMode(mode: FilterMode): FilterMode {
  return mode === "all" ? "any" : "all";
}

/** `{}` when there is no filter, else `{where}` or `{whereAny}`. */
export function modeParam(where: string, mode: FilterMode): { where?: string; whereAny?: string } {
  const text = where.trim();
  if (text === "") return {};
  return mode === "any" ? { whereAny: text } : { where: text };
}

/** A single clause means AND and OR are identical; say so instead of lying. */
export function modeHint(where: string, mode: FilterMode): string {
  const count = where.split("|").filter((part) => part.trim() !== "").length;
  if (count <= 1) return "单条件：全部满足与任一满足相同";
  return `${count} 个条件 · ${modeLabel(mode)}`;
}
