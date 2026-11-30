// Column styling is presentation only: alignment, bold and a palette colour per
// column, remembered per sheet. It never becomes a journal operation.

export const COLUMN_STYLE_KEY = "csvx.columnstyle.v1";

export type ColumnAlign = "left" | "center" | "right";
export const STYLE_COLORS = ["", "#c0392b", "#1e8449", "#1f6feb", "#b8860b", "#6b7280"] as const;

export interface ColumnStyle {
  align: ColumnAlign;
  bold: boolean;
  color: string;
}

export const DEFAULT_STYLE: ColumnStyle = { align: "left", bold: false, color: "" };

export interface StyleStore {
  [path: string]: { [column: string]: ColumnStyle };
}

export function normalizeStyle(value: unknown): ColumnStyle {
  if (!value || typeof value !== "object" || Array.isArray(value)) return { ...DEFAULT_STYLE };
  const entry = value as Record<string, unknown>;
  const align =
    entry.align === "center" || entry.align === "right" ? entry.align : ("left" as ColumnAlign);
  const color =
    typeof entry.color === "string" && (STYLE_COLORS as readonly string[]).includes(entry.color)
      ? entry.color
      : "";
  return { align, bold: entry.bold === true, color };
}

export function styleFor(store: StyleStore, path: string, column: string): ColumnStyle {
  return normalizeStyle(store[path]?.[column]);
}

/** A style identical to the default is dropped so the store stays small. */
export function setStyle(
  store: StyleStore,
  path: string,
  column: string,
  style: ColumnStyle,
): StyleStore {
  const normal = normalizeStyle(style);
  const forPath = { ...(store[path] ?? {}) };
  if (normal.align === "left" && !normal.bold && normal.color === "") delete forPath[column];
  else forPath[column] = normal;
  return { ...store, [path]: forPath };
}

export function styleLabel(style: ColumnStyle): string {
  const parts: string[] = [];
  if (style.align !== "left") parts.push({ center: "居中", right: "右对齐", left: "" }[style.align]);
  if (style.bold) parts.push("加粗");
  if (style.color) parts.push("彩色");
  return parts.length === 0 ? "默认" : parts.join(" · ");
}

export function loadStyles(): StyleStore {
  try {
    const raw = globalThis.localStorage?.getItem(COLUMN_STYLE_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const store: StyleStore = {};
    for (const [path, columns] of Object.entries(parsed as Record<string, unknown>)) {
      if (!columns || typeof columns !== "object" || Array.isArray(columns)) continue;
      const forPath: { [column: string]: ColumnStyle } = {};
      for (const [column, style] of Object.entries(columns as Record<string, unknown>)) {
        forPath[column] = normalizeStyle(style);
      }
      store[path] = forPath;
    }
    return store;
  } catch {
    return {};
  }
}

export function saveStyles(store: StyleStore): void {
  try {
    globalThis.localStorage?.setItem(COLUMN_STYLE_KEY, JSON.stringify(store));
  } catch {
    // Blocked storage must not break the grid.
  }
}
