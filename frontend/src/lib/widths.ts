// Column widths: estimate from the header and a few sample cells, clamped so a
// long free-text column cannot push the whole grid wider than the viewport.

export const MIN_COLUMN_WIDTH = 80;
export const MAX_COLUMN_WIDTH = 320;
export const CELL_PADDING = 24;
export const CHAR_WIDTH = 7.2;

/** Widest of header + samples, in characters, then clamped to pixels. */
export function estimateWidth(
  header: string,
  samples: (string | undefined)[],
  min = MIN_COLUMN_WIDTH,
  max = MAX_COLUMN_WIDTH,
): number {
  let longest = header.length;
  for (const sample of samples) {
    if (typeof sample === "string" && sample.length > longest) longest = sample.length;
  }
  const pixels = Math.round(longest * CHAR_WIDTH + CELL_PADDING);
  return Math.max(min, Math.min(max, pixels));
}

export function columnWidths(
  columns: string[],
  rows: (string | undefined)[][],
  sampleRows = 20,
): number[] {
  return columns.map((column, index) =>
    estimateWidth(
      column,
      rows.slice(0, sampleRows).map((row) => row[index]),
    ),
  );
}

/** Sticky offsets: the row-number cell plus every earlier column's width. */
export function leftOffsets(widths: number[], rowNumberWidth: number): number[] {
  let left = rowNumberWidth;
  return widths.map((width) => {
    const offset = left;
    left += width;
    return offset;
  });
}
