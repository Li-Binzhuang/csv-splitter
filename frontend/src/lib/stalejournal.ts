// 「这条编辑记录看起来不属于这张表」——把判断依据写成一句话。
//
// 只给「可能」两个字，用户两个按钮都不敢按；给出**几条编辑、journal 何时改、底稿何时改**，
// 他才能自己判断该丢弃还是仍然应用（12-16 PM 要求）。

export interface StaleJournalFacts {
  operations: number;
  /** journal 最后修改时间（unix 秒，0 = 不知道） */
  journalMtime: number;
  /** 底稿最后修改时间（unix 秒，0 = 不知道） */
  baseMtime: number;
}

function stamp(seconds: number): string {
  if (!seconds) return "时间未知";
  const at = new Date(seconds * 1000);
  const pad = (value: number) => String(value).padStart(2, "0");
  // 带秒：两处时间常常只差几十秒甚至几秒，只写分钟会出现「都是 12:04」这种看不出差别的结果。
  return `${pad(at.getMonth() + 1)}-${pad(at.getDate())} ${pad(at.getHours())}:${pad(at.getMinutes())}:${pad(at.getSeconds())}`;
}

/** 横幅正文：先说不属于它的判断，再给依据。 */
export function staleJournalSentence(facts: StaleJournalFacts): string {
  const edits = facts.operations === 1 ? "1 处编辑" : `${facts.operations} 处编辑`;
  return `这条记录有 ${edits}、最后修改于 ${stamp(facts.journalMtime)}，而当前文件改于 ${stamp(facts.baseMtime)}——所以它可能来自改名前的同一张表，也可能根本属于别的表；你现在看到的值可能不是这张表的。`;
}

/** 两个按钮上各自会发生什么（按钮旁的一行小字，避免误点）。 */
export function staleJournalChoices(): { keep: string; discard: string } {
  return {
    keep: "应用这条旧记录（默认行为）",
    discard: "删掉这条记录，只读磁盘内容（不可撤销）",
  };
}

/**
 * 丢弃本身不可撤销，而它和「仍然应用」并排放在同一个横幅里——一次误点就把编辑全没了。
 * 所以按钮先说清「不可撤销」，点第一次只是把按钮变成一声反问，第二次才真的删。
 */
export function discardLabel(armed: boolean): string {
  return armed ? "真的丢弃（这些编辑就没了）" : "丢弃这条编辑记录（不可撤销）";
}

/** 已进入「等你再点一次」阶段时，按钮上那句提示：先说后果，再给退路。 */
export function discardArmedTitle(): string {
  return "再点一次才真的删除；想保住这些编辑，先别点，用「导出 ▾」存一份（导出会把编辑一起写进去）";
}
