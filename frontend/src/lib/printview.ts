// Print preview text: what the browser will print (the window on screen), never
// a re-query. The grid only holds the rendered window, so the copy says so.

export interface PrintScope {
  path: string;
  where: string;
  order: string;
  visible: number;
}

export function printSummary(scope: PrintScope): string {
  const parts = [`${scope.path}`];
  if (scope.where) parts.push(`筛选 ${scope.where}`);
  if (scope.order) parts.push(`排序 ${scope.order}`);
  parts.push(`当前窗口 ${scope.visible} 行`);
  return parts.join(" · ");
}

/** Rough sheet count for the window, assuming `perPage` rows per printed page. */
export function pageCount(visible: number, perPage = 40): number {
  if (visible <= 0) return 0;
  return Math.ceil(visible / Math.max(1, perPage));
}

export function printTitle(path: string): string {
  const base = path.split("/").pop() ?? path;
  return base === "" ? "csvx" : `csvx · ${base}`;
}
