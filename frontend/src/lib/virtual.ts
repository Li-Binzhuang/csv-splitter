// Virtual-scroll arithmetic for a CSV whose row count the backend reports but
// whose rows arrive window by window. Nothing here touches the network.

export const ROW_HEIGHT = 24;
export const BLOCK_SIZE = 200;

/**
 * Above this many rows, fetch the final block up front.
 *
 * The scrollbar can carry a reader from row 1 to the last row in one drag, with no
 * "approaching the end" moment to prefetch at, so the tail block is otherwise fetched only
 * after they land. One extra 200-row request while the sheet opens buys a jump that needs no
 * fetch at all; below this size the jump is short enough that the request would be waste.
 */
export const TAIL_PREFETCH_ROWS = 100_000;
export const OVERSCAN = 10;

export interface VisibleRange {
  /** First rendered row index (0-based). */
  from: number;
  /** One past the last rendered row index. */
  to: number;
  /** Height of the spacer above the rendered rows, in px. */
  topPad: number;
  /** Height of the spacer below the rendered rows, in px. */
  bottomPad: number;
  /** Total scroll height for `total` rows. */
  totalHeight: number;
}

export function blockOf(row: number): number {
  return Math.floor(row / BLOCK_SIZE);
}

export function blocksFor(from: number, to: number): number[] {
  if (to <= from) return [];
  const first = blockOf(from);
  const last = blockOf(to - 1);
  const blocks: number[] = [];
  for (let block = first; block <= last; block += 1) blocks.push(block);
  return blocks;
}

/** Which rows must be painted for a viewport at `scrollTop`. */
export function visibleRange(
  scrollTop: number,
  viewportHeight: number,
  total: number,
  rowHeight = ROW_HEIGHT,
  overscan = OVERSCAN,
): VisibleRange {
  const totalHeight = total * rowHeight;
  if (total <= 0) {
    return { from: 0, to: 0, topPad: 0, bottomPad: 0, totalHeight: 0 };
  }
  const first = Math.floor(scrollTop / rowHeight) - overscan;
  const count = Math.ceil(viewportHeight / rowHeight) + overscan * 2;
  const from = Math.max(0, Math.min(first, total - 1));
  const to = Math.max(from, Math.min(from + count, total));
  return {
    from,
    to,
    topPad: from * rowHeight,
    bottomPad: (total - to) * rowHeight,
    totalHeight,
  };
}

/** Bounded LRU of row windows keyed by block index. */
export class WindowCache {
  private readonly store = new Map<number, string[][]>();
  private readonly maxBlocks: number;

  constructor(maxBlocks = 64) {
    this.maxBlocks = maxBlocks;
  }

  get size(): number {
    return this.store.size;
  }

  get(block: number): string[][] | undefined {
    const value = this.store.get(block);
    if (value) {
      // Refresh recency.
      this.store.delete(block);
      this.store.set(block, value);
    }
    return value;
  }

  set(block: number, rows: string[][]): void {
    this.store.set(block, rows);
    while (this.store.size > this.maxBlocks) {
      const oldest = this.store.keys().next().value;
      if (oldest === undefined) break;
      this.store.delete(oldest);
    }
  }

  clear(): void {
    this.store.clear();
  }
}
