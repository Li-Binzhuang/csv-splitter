// Column-filter grammar for the workspace. The backend parses each clause
// (crates/core/src/filter.rs) and joins `where` clauses with `|` as AND
// (serve.rs `filter_clause`); this file only builds strings.

export interface Operator {
  token: string;
  label: string;
  needsValue: boolean;
}

const TEXT_OPS: Operator[] = [
  { token: "=", label: "equals", needsValue: true },
  { token: "!=", label: "not equals", needsValue: true },
  { token: "~", label: "contains", needsValue: true },
  { token: "empty", label: "is empty", needsValue: false },
  { token: "notempty", label: "not empty", needsValue: false },
];

const NUMBER_OPS: Operator[] = [
  { token: "=", label: "=", needsValue: true },
  { token: "!=", label: "≠", needsValue: true },
  { token: ">", label: ">", needsValue: true },
  { token: ">=", label: "≥", needsValue: true },
  { token: "<", label: "<", needsValue: true },
  { token: "<=", label: "≤", needsValue: true },
];

const DATE_OPS: Operator[] = NUMBER_OPS;

/** Operators offered for a `/schema` kind; unknown kinds fall back to text. */
export function operatorsFor(kind: string | undefined): Operator[] {
  switch ((kind ?? "").toLowerCase()) {
    case "number":
      return NUMBER_OPS;
    case "date":
      return DATE_OPS;
    case "empty":
      return TEXT_OPS.filter((op) => !op.needsValue);
    default:
      return TEXT_OPS;
  }
}

/**
 * Build one clause, or `null` when the inputs cannot form one. A blank value is
 * only legal for the value-free operators; the caller shows that as a hint
 * instead of sending an empty filter.
 */
export function buildClause(
  column: string,
  op: string,
  value: string,
  /** 保留值两侧的空白。默认裁掉（用户手输时更可能是误敲的），但「同一件事的另一种写法」必须原样保留，
   *  否则 `city= paris` 会被裁成 `city=paris`，筛到的是另一组行——实测过，筛错了。 */
  keepWhitespace = false,
): string | null {
  const name = column.trim();
  if (!name) return null;
  if (op === "empty" || op === "notempty") {
    return `${name} ${op}`;
  }
  const text = keepWhitespace ? value : value.trim();
  if (text.trim() === "") return null;
  // `in` needs a comma list; everything else takes a single token.
  return `${name}${op}${text}`;
}

/** The backend turns `|` into AND between clauses. */
export function joinClauses(clauses: string[]): string {
  return clauses.filter((clause) => clause.trim() !== "").join("|");
}
