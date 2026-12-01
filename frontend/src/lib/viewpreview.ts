// Named-view preview: show the saved filter and sort before restoring.

import type { NamedView } from "./namedviews.ts";

export function viewPreview(view: NamedView | null): string {
  if (!view) return "";
  const parts: string[] = [];
  parts.push(view.where.trim() === "" ? "无筛选" : `筛选 ${view.where}`);
  parts.push(view.order.trim() === "" ? "无排序" : `排序 ${view.order}`);
  return parts.join(" · ");
}

export function viewPreviewLines(view: NamedView | null): string[] {
  if (!view) return [];
  const lines: string[] = [];
  if (view.where.trim() !== "") lines.push(`筛选：${view.where}`);
  if (view.order.trim() !== "") lines.push(`排序：${view.order}`);
  return lines;
}
