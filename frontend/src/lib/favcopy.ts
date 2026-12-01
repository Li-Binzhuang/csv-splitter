// Derive a unique name when duplicating a saved filter set.

export function copyName(base: string, existing: readonly string[]): string {
  const first = `${base} 副本`;
  if (!existing.includes(first)) return first;
  let n = 2;
  while (existing.includes(`${first} ${n}`)) n += 1;
  return `${first} ${n}`;
}

export function copyCount(): number {
  return 1;
}
