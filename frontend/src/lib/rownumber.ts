// Row-number gutter width: keep the widest row label readable instead of a
// fixed 56 px that clips five-million-row sheets.

export const ROW_NUMBER_MIN_WIDTH = 56;

export function rowNumberWidth(total: number): number {
  const digits = String(Math.max(0, Math.floor(total))).length;
  return Math.max(ROW_NUMBER_MIN_WIDTH, 36 + digits * 8);
}

export function rowNumberGutterLabel(total: number): string {
  return `${rowNumberWidth(total)}px 行号列`;
}
