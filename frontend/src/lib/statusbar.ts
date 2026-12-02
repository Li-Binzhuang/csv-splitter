// The status line already knows the sheet's size; today it only says it. Two of those
// facts are natural buttons — jump to the end, or start an export in the encoding shown —
// and both are ordinary navigation, so nothing has to be rolled back.

export interface RowCountChip {
  text: string;
  /** Clickable only when there is somewhere to go. */
  clickable: boolean;
  title: string;
}

export function rowCountChip(total: number, matched: number | null): RowCountChip {
  const shown = matched && matched > 0 ? matched : total;
  const text = matched && matched > 0 ? `已筛选 ${shown.toLocaleString()} 行` : `共 ${total.toLocaleString()} 行`;
  if (total <= 1) {
    return { text, clickable: false, title: total === 1 ? "只有一行" : "没有数据行" };
  }
  return {
    text,
    clickable: true,
    title: `点一下跳到第 ${total.toLocaleString()} 行（最后一行）；Home 可回到第 1 行`,
  };
}

/** 0-based index of the last row, or null when there is nothing to jump to. */
export function lastRowIndex(total: number): number | null {
  return total > 1 ? total - 1 : null;
}
