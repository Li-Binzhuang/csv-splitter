// A tiny type badge on the header, from `/schema`'s inferred kind. It helps a
// user see which columns numbers and dates live in without opening anything.

export interface TypeBadge {
  short: string;
  label: string;
  tone: "number" | "date" | "text" | "bool";
}

export function typeBadge(kind: string | undefined): TypeBadge {
  switch ((kind ?? "").toLowerCase()) {
    case "number":
    case "numeric":
    case "integer":
    case "float":
      return { short: "数", label: "数字列：可做求和/均值/比较", tone: "number" };
    case "date":
    case "datetime":
    case "time":
      return { short: "日", label: "日期列：可按时间排序/筛选", tone: "date" };
    case "boolean":
    case "bool":
      return { short: "是", label: "布尔列：真/假两种取值", tone: "bool" };
    default:
      return { short: "文", label: "文本列：按内容筛选/分组", tone: "text" };
  }
}

/** The kind in Chinese, for places that used to print the raw backend word. */
export function kindLabel(kind: string | undefined): string {
  return typeBadge(kind).label.split("：")[0];
}

export function badgeTitle(column: string, kind: string | undefined): string {
  return `${column} · ${typeBadge(kind).label}`;
}

/** One line for the clipboard: column, badge, and what the type can do. */
export function typeCopyText(column: string, kind: string | undefined): string {
  const badge = typeBadge(kind);
  return `${column}\t${badge.short}\t${badge.label}`;
}

export function typeCopyLabel(kind: string | undefined): string {
  return `复制数据类型（${typeBadge(kind).short}）`;
}
