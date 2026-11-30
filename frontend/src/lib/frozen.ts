// Frozen-column layout. `/rows` and `/sheet` report frozenColumns (names, in
// order); the table pins those to the left and scrolls the rest.

export const ROW_NUMBER_WIDTH = 56;
export const COLUMN_WIDTH = 120;

export interface FrozenLayout {
  /** Column names to pin, in header order. */
  frozen: string[];
  /** Column names that scroll horizontally. */
  scrolling: string[];
}

/** Only a prefix can be frozen: the backend freezes a leading run. */
export function frozenLayout(columns: string[], frozen: string[] | undefined): FrozenLayout {
  if (!frozen || frozen.length === 0) {
    return { frozen: [], scrolling: [...columns] };
  }
  const pinned: string[] = [];
  for (const column of columns) {
    if (frozen.includes(column)) pinned.push(column);
    else break;
  }
  return { frozen: pinned, scrolling: columns.slice(pinned.length) };
}

/** Left offset for the pinned column at `index` (after the row-number cell). */
export function frozenLeft(index: number, rowNumberWidth = ROW_NUMBER_WIDTH): number {
  return rowNumberWidth + index * COLUMN_WIDTH;
}

/** Pin the leading run up to and including `name`; unpin everything when it is pinned. */
export function togglePin(columns: string[], frozen: string[] | undefined, name: string): string[] {
  const current = frozenLayout(columns, frozen).frozen;
  const index = columns.indexOf(name);
  if (index < 0) return current;
  if (current.includes(name)) {
    // Unpin from `name` onward: the prefix must stay contiguous.
    return current.filter((column) => columns.indexOf(column) < index);
  }
  return columns.slice(0, index + 1);
}

/** Names that would be pinned after the toggle, for a chip's title text. */
export function pinLabel(columns: string[], frozen: string[] | undefined, name: string): string {
  return frozenLayout(columns, frozen).frozen.includes(name)
    ? `unpin through ${name}`
    : `pin through ${name}`;
}
