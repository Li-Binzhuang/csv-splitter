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

/** 列名 → 表格列号（A、B、…、AA）。地址用「列字母 + 行号」，和 Excel 的叫法一致。 */
export function columnLetter(index: number): string {
  let n = index + 1;
  let letters = "";
  while (n > 0) {
    const rem = (n - 1) % 26;
    letters = String.fromCharCode(65 + rem) + letters;
    n = Math.floor((n - 1) / 26);
  }
  return letters;
}

/** 从一行描述里读出它动过哪些格子（列 + 行），读不出来就返回空。 */
function addressesIn(text: string, columns: readonly string[]): string[] {
  const set = text.match(/set row (\d+) '([^']*)'/i);
  if (set) {
    const column = columns.indexOf(set[2]);
    return [column >= 0 ? `${columnLetter(column)}${set[1]}` : `${set[2]}@${set[1]}行`];
  }
  const fill = text.match(/fill (\d+) row(s)? '(.*?)'/i);
  if (fill) return [`${fill[3]} 共 ${fill[1]} 行`];
  const insert = text.match(/insert (\d+) row/i);
  if (insert) return [`插入 ${insert[1]} 行`];
  const del = text.match(/delete (\d+) row/i);
  if (del) return [`删除 ${del[1]} 行`];
  return [];
}

/**
 * 回退会动到哪些格子：**先把名字列出来**再让用户确认。
 * 只给「6 格」不够——他要判断的是「这 6 格是不是我想退的那 6 格」。
 */
export function affectedAddresses(
  rows: readonly HistoryRow[],
  keepBefore: number,
  columns: readonly string[],
  limit = 6,
): { addresses: string[]; more: number } {
  // 按时间正序列出：读者是在问「这次会退掉哪几步」，先发生的先退。
  const queued = rows.filter((row) => row.number >= keepBefore).sort((a, b) => a.number - b.number);
  const all = queued.flatMap((row) => addressesIn(row.text, columns));
  return { addresses: all.slice(0, limit), more: Math.max(0, all.length - limit) };
}

/** 长的地址清单压成一句，超出的用「…共 N 处」收尾。 */
export function addressSentence(addresses: readonly string[], more: number): string {
  if (addresses.length === 0) return "";
  const head = addresses.join("、");
  return more > 0 ? `${head}…共 ${addresses.length + more} 处` : head;
}
