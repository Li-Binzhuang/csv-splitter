// Selection rectangle: inclusive rows × columns between the cursor and the
// anchor. Two fields only, shown while a multi-cell range is active.

export interface CellPoint {
  row: number;
  col: number;
}

export interface RangeShape {
  rows: number;
  cols: number;
}

export function rangeShape(selection: CellPoint | null, focus: CellPoint | null): RangeShape {
  if (!selection && !focus) return { rows: 0, cols: 0 };
  if (!selection || !focus) return { rows: 1, cols: 1 };
  return {
    rows: Math.abs(focus.row - selection.row) + 1,
    cols: Math.abs(focus.col - selection.col) + 1,
  };
}

export function rangeFields(shape: RangeShape): string[] {
  return [`${shape.rows} 行`, `${shape.cols} 列`];
}

export function rangeLabel(shape: RangeShape): string {
  return shape.rows === 0 ? "未选择" : `选区 ${shape.rows}×${shape.cols}`;
}

export function isMultiCell(shape: RangeShape): boolean {
  return shape.rows > 1 || shape.cols > 1;
}
