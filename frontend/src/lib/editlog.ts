// 「我改了什么」——把 journal 里那串内部记录翻成人能读的历史。
//
// 已知的两处缺口，**不假装有**（夜间不拍板，记进 docs/NIGHT_QUEUE.md）：
// 1. journal 记录里**没有时间戳**，所以这里没有「什么时候改的」这一列；
// 2. journal 只存**写入值**，不存改前值，所以这里只有「→ 新值」，没有「原值 →」。
// 两处都属于格式变更，白天决定。

export interface JournalOp {
  tag: string;
  description: string;
}

export interface HistoryRow {
  /** 从 1 开始，给人看的序号（越靠上越新）。 */
  number: number;
  tag: string;
  /** 一行话，来自后端（含新值）。 */
  text: string;
  /** 这一步牵动几格/几行；用于「撤回到这里会影响多少」。 */
  cells: number;
}

/** 一步改动的规模：`set` 一类的算格，`insert`/`delete` 一类的算行。 */
export function opCells(op: JournalOp): number {
  const description = op.description;
  const match = description.match(/(\d+)\s*(cell|row|格|行)/i);
  if (match) return Number(match[1]);
  return 1;
}

/** 新的一步在最上面：读者关心的是「刚才那条」。 */
export function historyRows(ops: readonly JournalOp[]): HistoryRow[] {
  return ops
    .map((op, index) => ({
      number: index + 1,
      tag: op.tag,
      text: op.description,
      cells: opCells(op),
    }))
    .slice()
    .reverse();
}

/** 「撤回到第 N 条之前」会退回多少步、影响多少格——执行前必须先把这句给用户看。 */
export function rewindImpact(rows: readonly HistoryRow[], keepBefore: number): { steps: number; cells: number } {
  const undone = rows.filter((row) => row.number >= keepBefore);
  return {
    steps: undone.length,
    cells: undone.reduce((sum, row) => sum + row.cells, 0),
  };
}

export function rewindSentence(steps: number, cells: number): string {
  if (steps === 0) return "这一条之前没有可退的改动";
  return `会退回 ${steps} 步、影响 ${cells} 格；退回的每一步都能用「重做」再回来`;
}

/** 历史长度的三种说法：没有、正常、太长。 */
export function historyNote(count: number): string {
  if (count === 0) return "这份表还没有改动记录：改一格就会出现在这里";
  if (count > 500) return `共有 ${count} 条改动，只显示最近 200 条（更早的仍可用「撤销」一步步退回）`;
  return `共 ${count} 条改动`;
}
