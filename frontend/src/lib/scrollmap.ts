// Compressed scrolling: one scroll container is capped by the browser (Chrome stops at
// 33,554,430 px), so a 5,000,000-row sheet at 24.5 px wants 122,500,000 px and the
// scrollbar can only reach row ~1,369,569 — 27% of the file. Above the cap the grid
// maps the reachable space onto every row instead of giving each row its pixels; below
// it the map is the identity, so ordinary sheets scroll exactly as they did before.

import type { VisibleRange } from "./virtual.ts";
import { OVERSCAN, ROW_HEIGHT } from "./virtual.ts";

/**
 * How much scroll space a compressed sheet gets. The real cap is 33,554,430 px; the
 * slack absorbs the sticky header, the frozen rows and the browser's own rounding.
 */
export const MAX_SCROLL = 33_000_000;

/** Pixel height of `total` rows at `rowHeight` px each; 0 for degenerate input. */
export function contentHeight(total: number, rowHeight: number): number {
  if (!Number.isFinite(total) || !Number.isFinite(rowHeight)) return 0;
  if (total <= 0 || rowHeight <= 0) return 0;
  return total * rowHeight;
}

/** Would this sheet be taller than the browser can scroll? */
export function isCompressed(total: number, rowHeight: number): boolean {
  return contentHeight(total, rowHeight) > MAX_SCROLL;
}

/** A usable row height for scroll maths: the caller's number, or 1 for junk. */
function stepFor(rowHeight: number): number {
  return Number.isFinite(rowHeight) && rowHeight > 0 ? rowHeight : 1;
}

function clampRow(row: number, total: number): number {
  if (!Number.isFinite(row)) return 0;
  return Math.min(total - 1, Math.max(0, row));
}

function clampScroll(scrollTop: number): number {
  if (!Number.isFinite(scrollTop)) return 0;
  return Math.min(MAX_SCROLL, Math.max(0, scrollTop));
}

/**
 * Scroll pixels per row. 1:1 while the sheet fits in the container; once compressed,
 * the whole file shares `MAX_SCROLL` pixels, so a row is a fraction of a pixel.
 */
export function scrollStep(total: number, rowHeight: number): number {
  const step = stepFor(rowHeight);
  if (!isCompressed(total, step) || total <= 1) return step;
  return MAX_SCROLL / (total - 1);
}

/**
 * The row whose top sits at `scrollTop`. The identity of `scrollTop / rowHeight`
 * below the cap; above it, the reachable pixels are spread evenly over all rows.
 */
export function rowFromScrollTop(scrollTop: number, total: number, rowHeight: number): number {
  if (!Number.isFinite(total) || total <= 0) return 0;
  if (!Number.isFinite(scrollTop)) return 0;
  const top = Math.max(0, scrollTop);
  if (!isCompressed(total, rowHeight)) {
    return clampRow(Math.floor(top / stepFor(rowHeight)), total);
  }
  // Exactly MAX_SCROLL must land on the last row, not one short of it.
  return clampRow(Math.floor((top / MAX_SCROLL) * (total - 1)), total);
}

/** The scroll offset that puts `row` at the top of the viewport: the inverse map. */
export function scrollTopForRow(row: number, total: number, rowHeight: number): number {
  if (!Number.isFinite(total) || total <= 0) return 0;
  const target = clampRow(row, total);
  if (!isCompressed(total, rowHeight)) {
    return target * stepFor(rowHeight);
  }
  // The last row owns the far end of the scrollbar, so the end of the file is reachable.
  if (target >= total - 1) return MAX_SCROLL;
  // Exact inverse of `rowFromScrollTop`, which reads `floor(top / MAX_SCROLL * (total-1))`.
  // `target * scrollStep(...)` looked equivalent but landed one row early: jumping to row
  // 1,000,000 put row 999,999 at the top, and the header said 999,999 while the user asked
  // for a million.
  return Math.min(MAX_SCROLL, Math.ceil((target * MAX_SCROLL) / (total - 1)));
}

export interface CompressedRangeOptions {
  /** Rows painted above and below the window. */
  overscan?: number;
  /** Sticky header plus pinned rows: viewport pixels that never show a scrolling row. */
  pinned?: number;
}

/**
 * The painted window for a compressed sheet. The two spacers plus the painted rows add
 * up to a constant budget, so the scrollbar does not move as the window slides: the top
 * spacer is the scroll offset itself, and the bottom spacer takes the rest.
 *
 * The budget is `MAX_SCROLL` plus the row area, so the last page starts on the last rows:
 * without it the bottom of the scrollbar stopped a viewport short of row `total-1`,
 * because what the user can reach is `content - viewportHeight`, not `content`.
 */
export function compressedRange(
  scrollTop: number,
  viewportHeight: number,
  total: number,
  rowHeight = ROW_HEIGHT,
  options: CompressedRangeOptions = {},
): VisibleRange {
  const overscan = options.overscan ?? OVERSCAN;
  const pinned = Number.isFinite(options.pinned) ? Math.max(0, options.pinned ?? 0) : 0;
  const step = stepFor(rowHeight);
  const top = clampScroll(scrollTop);
  const from = rowFromScrollTop(top, total, step);
  const room = Number.isFinite(viewportHeight) ? Math.max(0, viewportHeight) : 0;
  // No overscan above `from`: the top spacer is exactly the scroll offset, which is
  // what keeps "rowFromScrollTop(scrollTop) is the row at the top edge" true.
  const count = Math.ceil(room / step) + overscan;
  const to = Math.max(from, Math.min(from + count, total));
  const rendered = (to - from) * step;
  const full = contentHeight(total, step);
  // Where the map must be at the bottom for the final page to fill the row area.
  const rowRoom = Math.max(0, room - pinned);
  const page = Math.floor(rowRoom / step);
  const target = Math.max(0, total - 1 - page);
  const budget =
    full > MAX_SCROLL
      ? Math.min(MAX_SCROLL, (MAX_SCROLL * (target + 0.5)) / Math.max(1, total - 1)) + rowRoom
      : MAX_SCROLL;
  return {
    from,
    to,
    topPad: top,
    bottomPad: Math.max(0, budget - top - rendered),
    totalHeight: budget,
  };
}

/**
 * One short sentence for the status line when the sheet is taller than a browser can
 * scroll, or null when it fits. Compression is invisible until you notice the scrollbar
 * moving two or three times as many rows as usual, so the grid says it out loud.
 */
export function compressionNote(total: number, rowHeight = ROW_HEIGHT): string | null {
  if (!isCompressed(total, rowHeight)) return null;
  const wanted = contentHeight(total, rowHeight);
  const factor = Math.round((wanted / MAX_SCROLL) * 10) / 10;
  return `滚动已压缩：同样的拖动距离覆盖约 ${factor} 倍的行，拖到底即末行`;
}
