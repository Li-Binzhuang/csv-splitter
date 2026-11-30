// Batch fill of search hits: one `set:` op per matched row. The transaction
// grammar splits ops on `;` and fields on the first three `:`, so a value that
// contains `;` cannot be encoded and is refused here instead of silently
// corrupting the batch.

export const MAX_REPLACE_ROWS = 500;

export function replaceOps(
  rows: number[],
  column: string,
  value: string,
  max = MAX_REPLACE_ROWS,
): string | null {
  const name = column.trim();
  if (!name) return null;
  if (value.includes(";")) return null;
  const capped = rows.slice(0, max);
  const ops = capped.map((row) => `set:${row}:${name}:${value}`);
  return ops.length === 0 ? "" : ops.join(";");
}
