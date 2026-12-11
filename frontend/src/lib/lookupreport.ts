// 跨表引用之后，读者最先要知道的是「有几行没配上」。后端把 summary 里的三个数字发成了
// `matched 25 of 30; missing 5`；这里把它翻译成一句话，并把数字留给界面做后续动作（例如只看没匹配的行）。

export interface LookupCounts {
  matched: number;
  rows: number;
  missing: number;
}

const SUMMARY = /matched\s+(\d+)\s+of\s+(\d+);\s*missing\s+(\d+)/i;

/** 从 job 的消息列表里取回三个数字；取不到时返回 `null`（不猜）。 */
export function parseLookupCounts(messages: readonly string[] | undefined): LookupCounts | null {
  for (const message of messages ?? []) {
    const found = SUMMARY.exec(message);
    if (found) {
      return { matched: Number(found[1]), rows: Number(found[2]), missing: Number(found[3]) };
    }
  }
  return null;
}

/**
 * 只看没匹配的那些行的筛选子句。
 *
 * 取的是「带过来的第一列」在某一行等于 `#N/A`。输出表里同名列会被改名为 `<name>_ref`，
 * 所以两种写法都试：先原名，取不到再算 `_ref`。拿不到列名时返回 `null`，界面只显示数字、不挂假按钮。
 */
export function missingClause(columns: readonly string[], written: readonly string[]): string | null {
  const first = columns.map((name) => name.trim()).find((name) => name !== "");
  if (!first) return null;
  const writtenName = written.find((name) => name === first) ?? written.find((name) => name === `${first}_ref`);
  if (!writtenName) return null;
  return `${writtenName}=#N/A`;
}

/**
 * 一句话说清结果。
 *
 * 「5 行没有匹配」必须点名——Excel 的 `#N/A` 至少在格子里会喊一声，只说「匹配不到的显示 #N/A」
 * 等于把最需要看的那件事交给用户自己去数。
 */
export function lookupStatusText(out: string, counts: LookupCounts | null): string {
  if (!counts) {
    return `已生成 ${out}（匹配不到的行显示 #N/A）`;
  }
  if (counts.missing === 0) {
    return `已生成 ${out}：${counts.rows} 行全部匹配上了`;
  }
  return `已生成 ${out}：${counts.matched} / ${counts.rows} 行匹配上，${counts.missing} 行没有匹配（显示 #N/A）`;
}
