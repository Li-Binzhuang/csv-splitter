// Column order is presentation only: the backend's order defines the row data,
// and every feature addresses columns by name. A dropped column is remembered
// per sheet and re-normalised whenever the header changes.

export const COLUMN_ORDER_KEY = "csvx.columnorder.v1";

export interface OrderMap {
  [path: string]: string[];
}

/** Keep remembered names that still exist, append new ones in backend order. */
export function normalizeOrder(columns: readonly string[], stored: readonly string[]): string[] {
  const known = new Set(columns);
  const ordered: string[] = [];
  for (const name of stored) {
    if (known.has(name) && !ordered.includes(name)) ordered.push(name);
  }
  for (const name of columns) {
    if (!ordered.includes(name)) ordered.push(name);
  }
  return ordered;
}

/** Move `name` so it sits where `target` is now (dropping onto a header). */
export function moveColumn(order: readonly string[], name: string, target: string): string[] {
  if (name === target) return [...order];
  const from = order.indexOf(name);
  const to = order.indexOf(target);
  if (from === -1 || to === -1) return [...order];
  const next = [...order];
  next.splice(from, 1);
  next.splice(to, 0, name);
  return next;
}

export function applyOrder(columns: readonly string[], order: readonly string[]): string[] {
  return normalizeOrder(columns, order);
}

export function orderLabel(order: readonly string[]): string {
  return order.length <= 3 ? order.join(" · ") : `${order.slice(0, 3).join(" · ")} +${order.length - 3}`;
}
