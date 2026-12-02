// Three tabs open and the strip tells you nothing: one has a filter you forgot about,
// another has edits you never wrote. The mark is a few characters, but it is the only
// place that difference can live.

export interface TabFacts {
  where: string;
  order: string;
  /** Committed edits in the journal. */
  journalCount: number;
  /** Edits previewed but not applied yet. */
  staged: number;
}

export interface TabMark {
  /** Short text after the file name; empty when the tab is a plain read. */
  label: string;
  /** The same information in a sentence, for the tooltip. */
  title: string;
  /** How many previewed edits are still unwritten; the close button guards on this. */
  staged: number;
}

export function tabMark(facts: TabFacts): TabMark {
  const bits: string[] = [];
  const says: string[] = [];
  if (facts.where.trim() !== "") {
    bits.push("筛选");
    says.push("有筛选条件");
  }
  if (facts.order.trim() !== "") {
    bits.push("排序");
    says.push("有排序");
  }
  if (facts.staged > 0) {
    bits.push(`待提交 ${facts.staged}`);
    says.push(`${facts.staged} 处改动还没提交`);
  }
  if (facts.journalCount > 0) {
    bits.push(`已改 ${facts.journalCount}`);
    says.push(`已经写入 ${facts.journalCount} 处改动`);
  }
  if (bits.length === 0) return { label: "", title: "", staged: facts.staged };
  return { label: bits.join(" · "), title: says.join("；"), staged: facts.staged };
}

/** A tab whose label carries a mark needs a wider label so the text is not clipped. */
export function tabLabelWidth(name: string, mark: TabMark): number {
  const base = Math.max(6, name.length);
  return mark.label ? base + mark.label.length + 3 : base;
}
