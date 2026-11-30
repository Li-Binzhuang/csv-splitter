// Filter chips: every clause the app builds can be shown as a short human
// sentence, and removing one chip removes exactly that clause. The clause string
// stays the only thing the backend sees.

export interface ParsedClause {
  column: string;
  op: string;
  value: string;
}

const OP_LABELS: Record<string, string> = {
  "=": "等于",
  "!=": "不等于",
  "~": "包含",
  ">": "大于",
  ">=": "不小于",
  "<": "小于",
  "<<=": "不大于",
  empty: "为空",
  notempty: "非空",
};

export function parseClause(clause: string): ParsedClause | null {
  const text = clause.trim();
  if (!text) return null;
  const noValue = text.match(/^([^=<>~ ]+)\s+(empty|notempty)$/i);
  if (noValue) return { column: noValue[1], op: noValue[2].toLowerCase(), value: "" };
  const match = text.match(/^([^=<>~]+?)\s*(>=|<=|!=|~|=|>|<)\s*(.*)$/);
  if (!match) return null;
  return { column: match[1].trim(), op: match[2], value: match[3] };
}

/** "city 等于 Puebla" — no operator symbols, no query syntax on screen. */
export function describeClause(clause: string): string {
  const parsed = parseClause(clause);
  if (!parsed) return clause;
  if (parsed.op === "empty") return `${parsed.column} 为空`;
  if (parsed.op === "notempty") return `${parsed.column} 非空`;
  const op = OP_LABELS[parsed.op] ?? parsed.op;
  return `${parsed.column} ${op} ${parsed.value}`;
}

export function removeClause(clauses: readonly string[], index: number): string[] {
  return clauses.filter((_, position) => position !== index);
}

/** Drop every other chip, keeping exactly the one at `index`. */
export function keepOnly(clauses: readonly string[], index: number): string[] {
  const clause = clauses[index];
  return clause === undefined ? [] : [clause];
}

/** True when the chip came from a query we could not parse; it stays verbatim. */
export function isDescribed(clause: string): boolean {
  return parseClause(clause) !== null;
}
