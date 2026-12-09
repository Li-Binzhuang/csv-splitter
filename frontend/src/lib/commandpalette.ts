// The command palette: every menu entry, flattened and de-duplicated by command
// id, searchable by plain words. The palette runs the same command ids the menus
// send, so a palette row can never drift from a menu row.

import { MENUS, type MenuItem } from "./menus.ts";

export interface PaletteCommand {
  /** Command id the menu bar would send. */
  id: string;
  /** "条件格式…" as shown in the menu. */
  label: string;
  /** Menu the command came from ("格式"). */
  menu: string;
  /** Section header inside that menu ("条件格式"). */
  section: string;
  kind: MenuItem["kind"];
  /** Words that should find this row even though the label does not contain them. */
  keywords?: readonly string[];
}

/**
 * One row per command id, in menu order. A command offered by two menus keeps
 * the first menu it appears in; executing it is identical either way.
 */
export function paletteCommands(menus = MENUS): PaletteCommand[] {
  const seen = new Set<string>();
  const rows: PaletteCommand[] = [];
  for (const menu of menus) {
    for (const item of menu.items) {
      if (seen.has(item.id)) continue;
      seen.add(item.id);
      rows.push({
        id: item.id,
        label: item.label,
        menu: menu.label,
        section: item.section ?? "",
        kind: item.kind,
        keywords: item.keywords,
      });
    }
  }
  return rows;
}

/** Distinct command ids in the menus — the palette's coverage target. */
export function menuCommandIds(menus = MENUS): string[] {
  const ids = new Set<string>();
  for (const menu of menus) for (const item of menu.items) ids.add(item.id);
  return [...ids];
}

function matches(row: PaletteCommand, needle: string): boolean {
  return (
    row.label.toLowerCase().includes(needle) ||
    row.menu.toLowerCase().includes(needle) ||
    row.section.toLowerCase().includes(needle) ||
    (row.keywords ?? []).some((word) => word.toLowerCase().includes(needle))
  );
}

/**
 * Filter by substring and rank: label prefix first, then label contains, then
 * menu/section matches. An empty query returns every command.
 */
export function filterCommands(
  commands: readonly PaletteCommand[],
  query: string,
): PaletteCommand[] {
  const needle = query.trim().toLowerCase();
  if (needle === "") return [...commands];
  const scored: { row: PaletteCommand; score: number }[] = [];
  for (const row of commands) {
    if (!matches(row, needle)) continue;
    const label = row.label.toLowerCase();
    const score = label.startsWith(needle) ? 0 : label.includes(needle) ? 1 : 2;
    scored.push({ row, score });
  }
  return scored.sort((a, b) => a.score - b.score).map((entry) => entry.row);
}

/** "命令面板：58 个命令 · 匹配 3 个". */
export function paletteSummary(total: number, shown: number): string {
  if (total === 0) return "命令面板：没有可用命令";
  return shown === total
    ? `命令面板：${total} 个命令`
    : `命令面板：${total} 个命令 · 匹配 ${shown} 个`;
}

/** "格式 › 条件格式" — where the command lives. */
export function paletteGroup(row: PaletteCommand): string {
  return row.section ? `${row.menu} › ${row.section}` : row.menu;
}

/** Wrap-around movement for ArrowUp/ArrowDown in the list. */
export function stepIndex(current: number, length: number, delta: 1 | -1): number {
  if (length === 0) return -1;
  if (current < 0) return delta === 1 ? 0 : length - 1;
  return (current + delta + length) % length;
}

/**
 * The sheets themselves, as palette entries.
 *
 * With forty files in a directory the settings dropdown is the only way to switch, and a
 * `<select>` cannot be searched — you scroll and hope. The palette already answers "where is
 * that command"; answering "where is that file" costs one entry per sheet and no new surface.
 * The id carries the path so the caller does not have to parse a label back into a name.
 */
export function fileCommands(files: readonly string[], limit = 40): PaletteCommand[] {
  const unique = [...new Set(files.filter((name) => name.trim() !== ""))];
  return unique
    .slice(0, limit)
    .map((name) => ({
      id: `open:${name}`,
      label: name,
      menu: "打开",
      section: "文件",
      kind: "action" as const,
      keywords: [name.replace(/\.[^.]+$/, "")],
    }));
}

/** True when the palette row id names a sheet to open rather than a command to run. */
export function openedFile(id: string): string | null {
  return id.startsWith("open:") ? id.slice("open:".length) : null;
}

