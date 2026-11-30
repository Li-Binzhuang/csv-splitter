// The filtered window reports a lower bound once a result passes the cache prefix.
// `/filter` knows the exact matched count; this resolves the two into what the
// toolbar is allowed to claim.

export interface ResolvedTotal {
  total: number;
  exact: boolean;
}

export function resolveTotal(
  lower: { total: number; totalExact?: boolean },
  counted: number | null | undefined,
): ResolvedTotal {
  if (lower.totalExact !== false) return { total: lower.total, exact: true };
  if (typeof counted === "number" && Number.isFinite(counted) && counted >= lower.total) {
    return { total: counted, exact: true };
  }
  return { total: lower.total, exact: false };
}
