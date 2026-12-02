// One write, three places that report it: the notice bar, the activity panel and the
// journal. Written separately they drift ("2 处改动" vs "1 op" vs a silent panel), so all
// three strings come from this one function.

export interface WriteFacts {
  /** What the user did, in their words: `删除第 3 行`. */
  label: string;
  rowsBefore: number;
  rowsAfter: number;
  /** Operations the backend actually applied. */
  applied: number;
  /** The journal entry count after the write. */
  journalCount: number;
}

export interface Receipt {
  /** The single sentence under the toolbar. */
  notice: string;
  /** The same fact, phrased for the activity list (no button, no arrow shorthand). */
  activity: string;
  /** What the journal should show, so the two counts can be compared later. */
  journal: string;
}

function delta(before: number, after: number): string {
  const change = after - before;
  if (change === 0) return "行数不变";
  const sign = change > 0 ? "+" : "−";
  return `${sign}${Math.abs(change).toLocaleString()} 行`;
}

export function writeReceipt(facts: WriteFacts): Receipt {
  const change = delta(facts.rowsBefore, facts.rowsAfter);
  const applied = `${facts.applied.toLocaleString()} 处改动`;
  return {
    notice: `${facts.label} · ${applied}，${facts.rowsBefore.toLocaleString()} → ${facts.rowsAfter.toLocaleString()} 行`,
    activity: `${facts.label}（${change}，${applied}）`,
    journal: `日志 ${facts.journalCount.toLocaleString()} 条 · ${change}`,
  };
}

/**
 * The three strings must agree on the numbers; the panel uses this to catch a stale
 * activity entry instead of quietly showing an older operation.
 */
export function receiptAgrees(receipt: Receipt, rowsBefore: number, rowsAfter: number): boolean {
  // Compare the whole "20,120 → 20,119" phrase: substring matching would accept 20 inside
  // 20,120 and call a wrong receipt correct.
  const arrow = `${rowsBefore.toLocaleString()} → ${rowsAfter.toLocaleString()}`;
  return receipt.notice.includes(arrow) && receipt.activity.includes(delta(rowsBefore, rowsAfter));
}
