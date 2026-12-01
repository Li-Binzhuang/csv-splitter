// Where an edit would land. A page row is only a file row when nothing reorders the
// view: with a filter the server sends the real file rows (`rowIds`), and with a
// sort nothing does — so that case must refuse instead of writing to a guessed row.

export interface EditCoordinateState {
  /** The page row has a server-provided file row. */
  mapped: boolean;
  /** A filter clause is active. */
  filtered: boolean;
  /** A sort is active. */
  ordered: boolean;
}

/** `null` when the edit can be addressed exactly, otherwise the reason to show. */
export function editCoordinateProblem(state: EditCoordinateState): string | null {
  if (state.mapped) return null;
  if (!state.filtered && !state.ordered) return null;
  if (state.ordered) {
    return "排序视图下暂不支持直接改单元格：先清除排序（数据 → 清除排序）再编辑。";
  }
  return "当前筛选拿不到精确文件行（旧版 serve 或该条件暂不支持）：更新 serve，或清除筛选后再编辑。";
}
